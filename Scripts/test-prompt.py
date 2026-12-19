"""Run only the trusted specimen in Web/paper-prompt.js, never user-supplied prompts."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from xml.etree import ElementTree
from zipfile import ZipFile, ZIP_STORED

ROOT = Path(__file__).resolve().parents[1]
PROMPT = ROOT / "Web" / "paper-prompt.js"
EXAMPLE = ROOT / "resources" / "examples" / "paper-demo.scidrawpack"


def check(condition, message):
    if not condition:
        raise ValueError(message)


def generate():
    source = PROMPT.read_text(encoding="utf-8")
    # Compare the extracted text to the actual runtime string including non-ASCII labels.
    result = subprocess.run(
        ["node", "-e", source + "\nprocess.stdout.write(PaperPrompt)"],
        check=True, stdout=subprocess.PIPE, timeout=10
    )
    prompt = result.stdout.decode("utf-8")
    scripts = re.findall(
        r"^# SCIDRAW_EXAMPLE_BEGIN\n(.+?)^# SCIDRAW_EXAMPLE_END$", prompt, re.M | re.S
    )
    check(len(scripts) == 1, "Expected one self-contained Python specimen")
    with TemporaryDirectory(prefix="scidraw-prompt-") as directory:
        test = Path(directory) / "make.py"
        test.write_text(scripts[0], encoding="utf-8")
        command = [sys.executable, "-I", "-B", str(test)]
        run = subprocess.run(command, check=True, cwd=directory, timeout=10, stdout=subprocess.PIPE)
        path = Path(directory) / EXAMPLE.name
        data = path.read_bytes()
        digest = sha256(data).hexdigest()
        check(run.stdout.decode().strip() == f"{path.name} {digest}", "Incorrect reported file digest")
        retry = subprocess.run(command, cwd=directory, capture_output=True, timeout=10)
        check(retry.returncode != 0 and path.read_bytes() == data, "Specimen overwrote the first package")
        return data


def inspect(data):
    check(len(data) <= 32 * 1024**2, "Package exceeds archive budget")
    with ZipFile(BytesIO(data)) as z:
        check(z.testzip() is None and not z.comment, "Invalid ZIP")
        for entry in z.infolist():
            check(
                entry.compress_type == ZIP_STORED and not entry.flag_bits
                and not entry.extra and not entry.comment and entry.file_size <= 1024**2
                and not entry.is_dir() and entry.filename.isascii(),
                f"Incompatible ZIP header for {entry.filename}",
            )
        contents = {key: z.read(key) for key in z.namelist()}
        check(len(z.namelist()) == len(contents) == 6, "Duplicate or unexpected files")
    checks = json.loads(contents.pop("checksums.json"))
    check(checks == {k: sha256(v).hexdigest() for k, v in contents.items()}, "Incorrect checksums")
    manifest = json.loads(contents["manifest.json"])
    key = manifest["id"] + "@" + manifest["version"]
    check(key == "org.example.paper@1.0.1", "Check the plug-in type IDs in the GUI fixture")
    check(manifest["license"] in contents["LICENSE.txt"].decode("utf-8"), "Missing license")
    check(manifest["permissions"] == [] and manifest["rights"] ==
          {"snapshot": True, "shareSnapshot": True, "export": True}, "Unexpected permissions or rights")
    entries = {c["id"]: c for c in manifest["contributes"]}
    check(set(entries) == {"signal", "bins", "sampling"}, "Unexpected resource list")
    check(set(contents) == {"manifest.json", "LICENSE.txt"} | {c["src"] for c in entries.values()},
          "Undeclared files")
    svg = ElementTree.fromstring(contents[entries["signal"]["src"]])
    ns = "{http://www.w3.org/2000/svg}"
    check(svg.tag == ns + "svg" and svg.get("viewBox") == "0 0 22 16"
          and [e.tag for e in svg] == [ns + "rect", ns + "path", ns + "path"], "Invalid SVG")
    bins = json.loads(contents[entries["bins"]["src"]])
    template = json.loads(contents[entries["sampling"]["src"]])
    sizes = {"self:signal": entries["signal"]["sizeMm"], "self:bins": bins["sizeMm"]}
    nodes = {node["id"]: node for node in template["nodes"]}
    check(list(nodes) == ["wave", "cells"] and len(template["edges"]) == 1, "Wrong template structure")
    for node in nodes.values():
        check(all(0 <= x <= b - w for x, b, w in
                  zip(node["atMm"], template["boardMm"], sizes[node["type"]])), "Out-of-board node")
    defaults = {k: p["default"] for k, p in bins["parameters"].items()}
    check(defaults == nodes["cells"]["params"] == {"count": 16, "highlight": 4}, "Wrong defaults")
    check(template["edges"][0] == {"id": "link", "routing": "auto", "from": ["wave", "out"],
                                   "to": ["cells", "in"]}, "Wrong connection")
    try:
        from jsonschema import Draft202012Validator
    except ModuleNotFoundError:
        print("jsonschema unavailable, skipping optional schema validation")
    else:
        schema = json.loads((ROOT / "packages/contracts/plugin.schema.json").read_text(encoding="utf-8"))
        Draft202012Validator(schema).validate(manifest)
        for kind, value in (("component", bins), ("template", template)):
            Draft202012Validator({"$ref": "#/$defs/" + kind, "$defs": schema["$defs"]}).validate(value)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Check the built-in paper-to-templates example")
    parser.add_argument("--write", action="store_true", help="Refresh the committed example archive")
    args = parser.parse_args()
    archive = generate()
    inspect(archive)
    if args.write:
        EXAMPLE.write_bytes(archive)
    check(EXAMPLE.read_bytes() == archive, "Example is stale. Run python3 Scripts/test-prompt.py --write")
    print(f"PaperPrompt PASS, {EXAMPLE.name}, {len(archive)} bytes, SHA-256 {sha256(archive).hexdigest()}")
