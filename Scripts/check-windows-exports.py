"""Offline export checks for a trusted nine-scenario Windows QA log directory."""
import argparse
import json
from pathlib import Path
import re
from unicodedata import normalize
from xml.etree import ElementTree
from zipfile import ZipFile

from PIL import Image, ImageChops
import pymupdf

ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / "docs" / "verification" / "rust"
SCENARIOS = "ui handoff workspace languages settings agent publish production figures".split()
MM = 25.4 / 72


def check(condition, reason):
    if not condition:
        raise ValueError(reason)


def artifacts(logs, scenario):
    log = (logs / (scenario + ".log")).read_text(encoding="utf-8-sig")
    paths = re.findall(r"^QA client (.+)$", log, re.M)
    check(len(paths) == 1 and re.search(r"^SciDraw QA PASS ", log, re.M),
          f"{scenario} has no unique passing QA run")
    return Path(paths[0]) / "roundtrip"


def inspect(path, scenario):
    with ZipFile(path.with_suffix(".scidraw")) as project:
        doc = json.loads(project.read("document.json"))
    board = doc["boards"][0]
    size = [board["widthMm"], board["heightMm"]]
    # All inputs come from this app's own QA exporter.
    svg = ElementTree.parse(path.with_suffix(".svg")).getroot()
    for key, length in zip(("width", "height"), size):
        value = svg.attrib[key]
        check(value.endswith("mm") and abs(float(value[:-2]) - length) < .001, "SVG page size")
    with Image.open(path.with_suffix(".png")) as png:
        pixels = tuple(round(value * 300 / 25.4) for value in size)
        check(png.size == pixels and png.mode == "RGBA", "PNG size or color mode")
        check(all(abs(dpi - 300) < .1 for dpi in png.info["dpi"]), "PNG density")
        png.load()
    with pymupdf.open(path.with_suffix(".pdf")) as pdf:
        check(len(pdf) == 1, "PDF page count")
        page = pdf[0]
        check(max(abs(a * MM - b) for a, b in zip((page.rect.width, page.rect.height), size)) < .1,
              "PDF physical size")
        fonts = page.get_fonts()
        for font in fonts:
            check(pdf.extract_font(font[0])[3], f"Unembedded font {font[3]}")
        drawings = page.get_drawings()
        images = page.get_images()
        check(len(drawings) > 1, "Missing vector content")
        check(bool(images) == (scenario == "figures"), "Unexpected raster content")
        return dict(board_mm=size, png_px=pixels, vectors=len(drawings),
                    fonts=len(fonts), images=len(images))


def characters(page):
    # A character's actual origin survives line merging by text extractors.
    return [(chr(c[0]), *c[2]) for span in page.get_texttrace()
            for c in span["chars"] if not chr(c[0]).isspace()]


def coordinates(path):
    result = []
    for kind, *points in path["items"]:
        if kind == "re":
            # Quartz and svg2pdf wind a simple rectangle in opposite directions.
            result.extend(points[0])
        else:
            check(kind == "l", f"Unexpected handoff path command {kind}")
            for point in points:
                result.extend(point)
    if path["width"] is not None:
        result.append(path["width"])
    return result


def compare_handoff(path):
    reference = REFERENCE / "handoff"
    check(reference.with_suffix(".svg").read_bytes().splitlines()
          == path.with_suffix(".svg").read_bytes().splitlines(), "SVG reference differs")
    with pymupdf.open(reference.with_suffix(".pdf")) as before, \
            pymupdf.open(path.with_suffix(".pdf")) as after:
        a, b = before[0], after[0]
        old, new = a.get_drawings(), b.get_drawings()
        check(len(old) == len(new) == 40, "Vector path count")
        max_delta = 0.
        for left, right in zip(old, new):
            check(left["type"] == right["type"], "Drawing operation")
            u, v = coordinates(left), coordinates(right)
            check(len(u) == len(v), "Path length")
            max_delta = max(max_delta, max(abs(x - y) * MM for x, y in zip(u, v)))
        check(max_delta < .1, "Vector coordinates or stroke widths")
        old, new = characters(a), characters(b)
        svg = ElementTree.parse(reference.with_suffix(".svg"))
        expected = "".join("".join(t.itertext()) for t in svg.iter("{http://www.w3.org/2000/svg}text"))
        expected = "".join(expected.split())
        # MuPDF maps a few PingFang glyphs in this old Mac PDF to Unicode
        # radicals, including U+2ED3. Normalize only the archived comparison.
        archived = normalize("NFKC", "".join(c[0] for c in old)).replace("\u2ed3", "\u957f")
        check(len(old) == len(new) == 83 and archived == expected, "Archived text mapping")
        check("".join(c[0] for c in new) == expected, "Windows text differs from SVG")
        dx, dy = [max(abs(x[i] - y[i]) for x, y in zip(old, new)) * MM for i in (1, 2)]
        check(dy < .1, "Text baseline")
        # Report horizontal changes independently. Font advances differ across systems.
        names = sorted({entry[3].split("+")[-1] for entry in b.get_fonts()})
    with Image.open(reference.with_suffix(".png")) as old_png, \
            Image.open(path.with_suffix(".png")) as new_png:
        diff = ImageChops.difference(old_png.convert("RGBA"), new_png.convert("RGBA"))
        hist = diff.histogram()
        changed = sum(hist) - sum(hist[::256])
        error = sum((i % 256) * n for i, n in enumerate(hist)) / (255 * sum(hist))
        check(error < .01, "Windows PNG mean absolute channel error exceeds its provisional limit")
    return dict(vector_max_mm=max_delta, glyph_x_max_mm=dx, baseline_max_mm=dy,
                fonts=names, different_rgba=changed, total_rgba=sum(hist), normalized_mae=error)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, help="Logs directory printed by test-windows.ps1")
    logs = parser.parse_args().logs
    report = {name: inspect(artifacts(logs, name), name) for name in SCENARIOS}
    report["vs_archived_rust_mac"] = compare_handoff(artifacts(logs, "handoff"))
    print(json.dumps(report, indent=2))
