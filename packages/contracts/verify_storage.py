"""Offline developer check. Usage: python3 packages/contracts/verify_storage.py [example.scidraw ...]"""
import json
import re
import sys
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXAMPLES = ROOT / "resources" / "examples"
PACK = EXAMPLES / "geology"
SPEC = (ROOT / "科研绘图软件开发说明书.md").read_text(encoding="utf-8")
results = {"accepted": 0, "rejected": 0}


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def contract(name):
    schema = load(HERE / (name + ".schema.json"))
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


def check(validator, item):
    validator.validate(item)
    results["accepted"] += 1


def invalid(validator, item, changes):
    for path, value in changes:
        clone = deepcopy(item)
        parent = clone
        for part in path[:-1]:
            parent = parent[part]
        parent[path[-1]] = value
        if validator.is_valid(clone):
            raise AssertionError(f"Unexpectedly accepted {path} = {value!r}")
        results["rejected"] += 1


def original(heading):
    section = SPEC.split(heading, 1)[1]
    return json.loads(re.search(r"^```json\n(.*?)^```$", section, flags=re.M | re.S).group(1))


def inspect_archive(filename):
    # Only run on the developer's own example projects. ZIP validity and integrity
    # are independently checked by scidraw-storage and the native Rust suite.
    with ZipFile(filename) as archive:
        if len(archive.infolist()) > 1000 or sum(row.file_size for row in archive.infolist()) > 128 * 1024 * 1024:
            raise ValueError("Fixture outside archive budget")
        doc = json.loads(archive.read("document.json"))
        check(document, doc)
        photos = set()
        active = doc["boards"][0]["id"]
        boards = set()
        objects = set()
        for entry in doc.get("pages", [{"id": active}]):
            content = entry.get("content", doc)
            board = content["boards"][0]
            if (entry["id"] in boards or board["id"] != entry["id"] or
                    ("content" in entry) == (entry["id"] == active)):
                raise ValueError("Invalid page manifest")
            boards.add(entry["id"])
            for element in content["nodes"] + content["edges"] + content.get("groups", []):
                if element["id"] in objects:
                    raise ValueError("Duplicate object ID")
                objects.add(element["id"])
            for node in content["nodes"]:
                if node["boardId"] != board["id"]:
                    raise ValueError("Invalid board reference")
                if node["type"] == "core.photo":
                    p = node["params"]
                    path = "media/" + p["key"] + ".png"
                    photos.add(path)
                    image = archive.read(path)
                    dims = [int.from_bytes(image[i:i+4], "big") for i in (16, 20)]
                    if (not image.startswith(b"\x89PNG\r\n\x1a\n") or len(image) > 6 * 1024 * 1024
                            or sha256(image).hexdigest() != p["key"] or dims != p["pixels"]):
                        raise ValueError("Invalid photo payload")
                if "snapshotRef" in node:
                    check(snapshot, json.loads(archive.read(node["snapshotRef"])))
        if photos != {path for path in archive.namelist() if path.startswith("media/")}:
            raise ValueError("Unreferenced photo")


if __name__ == "__main__":
    document = contract("document")
    snapshot = contract("snapshot")
    plugin = contract("plugin")
    defs = plugin.schema["$defs"]
    component = Draft202012Validator({"$ref": "#/$defs/component", "$defs": defs})
    # Resolve the fragment's document and snapshot references offline.
    registry = Registry().with_resources(
        ((HERE / f"{key}.schema.json").as_uri(), Resource.from_contents(validator.schema))
        for key, validator in [("document", document), ("snapshot", snapshot)]
    )
    template = Draft202012Validator(
        {"$id": (HERE / "plugin.schema.json").as_uri(), "$ref": "#/$defs/template", "$defs": defs},
        registry=registry,
    )
    valid = [
        (document, "## 10 工程文件与恢复", EXAMPLES / "document.json"),
        (plugin, "### 16.1 manifest.json", PACK / "manifest.json"),
        (component, "### 16.3 components/sample-strip.json", PACK / "components/sample-strip.json"),
        (template, "### 16.4 templates/sampling.json", PACK / "templates/sampling.json"),
    ]
    for schema, heading, filename in valid:
        body = original(heading)
        if body != load(filename):
            raise AssertionError(f"{filename.name} drifted from the original specification")
        check(schema, body)
    doc = load(EXAMPLES / "document.json")
    manifest = load(PACK / "manifest.json")
    strip = load(PACK / "components/sample-strip.json")
    sample = load(PACK / "templates/sampling.json")
    check(document, {**doc, "format": "sfig"})
    blank = {"boards": [{**doc["boards"][0], "id": "b2"}], "nodes": [], "edges": [], "order": [],
             "guides": [{"axis": "x", "mm": 15.5}]}
    book = {**doc, "pages": [{"id": doc["boards"][0]["id"], "name": "A"},
                             {"id": "b2", "name": "B", "content": blank}]}
    check(document, book)
    invalid(document, book, [
        (["pages"], []), (["pages", 0, "content"], blank), (["pages", 1, "name"], "  "),
        (["pages", 1, "content", "pages"], []), (["pages", 1, "content", "guides", 0, "axis"], "z"),
        (["pages", 1, "content", "groups"], [{"id": "g", "members": ["n1", "n1"]}]),
    ])
    invalid(document, doc, [
        (["format"], "unknown"),
        (["schemaVersion"], 2), (["selectionVersion"], 7), (["boards", 0, "widthMm"], -1),
        (["revision"], 1.2), (["nodes", 0, "snapshotRef"], "../other.json"), (["order"], ["n12", "n12"]),
        (["nodes", 0, "snapshot"], {}), (["nodes", 0, "locks", "style"], 1),
        (["nodes", 0, "params", "count"], 0), (["nodes", 0, "frameMm", "x"], "42"),
        (["nodes", 0, "type"], "core.unknown"), (["nodes", 0, "overrides", "ink"], "url(x)"),
    ])
    styled = deepcopy(doc)
    node = styled["nodes"][0]
    node.update(rotationDeg=-45.5, skewDeg=20, flipY=True, lockAspect=False)
    node["overrides"].update(opacity=0.4, gradient=dict(end="#ddecff", angle=20),
                             shadow=dict(x=1, y=2, color="#223344", opacity=0.1))
    check(document, styled)
    invalid(document, styled, [
        (["nodes", 0, "rotationDeg"], 360.01), (["nodes", 0, "skewDeg"], -66),
        (["nodes", 0, "flipY"], "true"), (["nodes", 0, "lockAspect"], 1),
        (["nodes", 0, "overrides", "gradient", "end"], "url(x)"),
        (["nodes", 0, "overrides", "shadow", "opacity"], 1.1),
        (["nodes", 0, "overrides", "radiusMm"], -1),
    ])
    for version in ["1.5.1", "1.6.0", "1.6.1", "1.6.999999999", "1.7.0"]:
        check(plugin, {**manifest, "minAppVersion": version})
    invalid(plugin, manifest, [
        (["minAppVersion"], "1.7.1"), (["minAppVersion"], "1.8.0"),
        (["minAppVersion"], "1.04.0"), (["minAppVersion"], "2.0.0"),
        (["id"], "core.injected"), (["version"], "1.1"), (["apiVersion"], 2),
        (["permissions"], ["network"]), (["contributes", 0, "src"], "../file.svg"),
        (["contributes", 2, "kind"], "script"), (["rights", "shareSnapshot"], False),
    ])
    invalid(component, strip, [
        (["parameters", "count", "max"], 2001), (["parameters", "count", "default"], False),
        (["constraints", 0, "op"], "eval"), (["recipe", "kind"], "code"),
        (["recipe", "gapRatio"], 1), (["ports", 1, "at"], [2, 0.5]),
    ])
    invalid(template, sample, [
        (["nodes", 0, "type"], "other:asset"), (["edges", 0, "routing"], "broken"),
        (["edges", 0, "to"], ["strip"]), (["nodes", 1, "params", "highlight"], 101),
    ])
    with ZipFile(EXAMPLES / "geology.scidrawpack") as archive:
        digests = json.loads(archive.read("checksums.json"))
        for path, digest in digests.items():
            if sha256(archive.read(path)).hexdigest() != digest:
                raise AssertionError(f"Checksum mismatch for {path}")
    identity = "".join(f"{digests[path]}  {path}\n" for path in sorted(digests)).encode("ascii")
    snap = {
        "digest": sha256(identity).hexdigest(), "ports": strip["ports"],
        "author": manifest["author"], "license": manifest["license"], "rights": manifest["rights"],
        "parts": [{"kind": "rect", "x": round(3 * i + 0.15, 3), "y": 0, "w": 2.7, "h": 6,
                   "fill": "#215B9C" if i >= 13 else "#CEDBE8"} for i in range(25)],
    }
    check(snapshot, snap)
    desktop_version = load(ROOT / "apps/desktop/src-tauri/tauri.conf.json")["version"]
    for minimum in ("0.8.0", "0.8.1", "0.9.0", "1.0.0", "1.0.1", "1.1.0",
                    "1.2.0", "1.3.999999999", "1.4.0", "1.4.999999999", desktop_version):
        check(plugin, {**manifest, "minAppVersion": minimum})
    fragment = {
        "format": "scidraw.fragment", "category": "我的模板", "boardMm": [75, 6],
        "nodes": [{**doc["nodes"][0], "frameMm": {"x": 0, "y": 0, "w": 75, "h": 6}}],
        "order": ["n12"], "edges": [], "groups": [], "snapshots": {"snapshots/n12.json": snap},
    }
    check(template, fragment)
    invalid(template, fragment, [
        (["nodes"], []), (["nodes", 0, "boardId"], "other"), (["nodes", 0, "snapshot"], {}),
        (["format"], "other"), (["category"], "recent"), (["order"], []), (["script"], "run"),
        (["groups"], [{"id": "g1", "members": ["n12"]}]), (["boardMm", 1], 0),
        (["snapshots"], {"../n12.json": snap}),
        (["snapshots", "snapshots/n12.json", "rights", "shareSnapshot"], False),
    ])
    invalid(snapshot, snap, [
        (["ports", 0, "at"], [0, -1]), (["digest"], "missing"), (["parts"], []),
        (["parts", 0, "kind"], "script"), (["parts", 0, "fill"], "url(file:///x)"),
        (["parts", 0, "onclick"], "run"), (["parts", 0, "w"], 0), (["rights", "export"], False),
    ])
    # The standalone authoring contract must accept charts created by the host
    # and reject a photo even when its document-level parameters are valid.
    example = EXAMPLES / "science.scidraw"
    inspect_archive(example)
    with ZipFile(example) as archive:
        science = json.loads(archive.read("document.json"))
    chart = science["pages"][2]["content"]["nodes"][0]
    photo = science["nodes"][0]
    assert chart["type"] == "core.chart" and photo["type"] == "core.photo"
    def as_fragment(node):
        return {**fragment, "boardMm": [156, 110], "nodes": [{**node, "boardId": "b1"}],
                "order": [node["id"]], "snapshots": {}}
    check(template, as_fragment(chart))
    # Caption language belongs to the built-in sampling strip. A plug-in
    # defining its own strip still uses the original two-field parameter set.
    native = deepcopy(doc)
    band = native["nodes"][0]
    band["type"] = "core.strip"
    del band["snapshotRef"]
    for code in ("zh-CN", "zh-Hant", "en", "fr", "ja", "de", "es"):
        band["params"]["labelLocale"] = code
        check(document, native)
        check(template, as_fragment(band))
    invalid(document, native, [(["nodes", 0, "params", "labelLocale"], "xx")])
    invalid(template, as_fragment(band), [(["nodes", 0, "params", "labelLocale"], None)])
    invalid(document, doc, [(["nodes", 0, "params", "labelLocale"], "en")])
    if template.is_valid(as_fragment(photo)):
        raise AssertionError("Embedded photos do not belong in plug-in templates")
    results["rejected"] += 1
    for path in sys.argv[1:]:
        inspect_archive(path)
    print(json.dumps(results))
