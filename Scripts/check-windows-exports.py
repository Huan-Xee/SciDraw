"""Offline export checks for a trusted SciDraw 1.6 Windows QA log directory."""
import argparse
import hashlib
import json
from math import ceil, floor
from pathlib import Path
import re
from unicodedata import normalize
from xml.etree import ElementTree
from zipfile import ZipFile

from PIL import Image, ImageChops, ImageDraw, ImageStat
import pymupdf

ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / "docs" / "verification" / "rust"
SCENARIOS = "ui handoff workspace languages settings design agent publish production figures".split()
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


def rgb8(color):
    # Compare the figure's eight-bit color values after PDF color conversion.
    return None if color is None else tuple(round(channel * 255) for channel in color)


def characters(page):
    # A character's actual origin survives line merging by text extractors.
    return [(chr(c[0]), *c[2], span["size"], rgb8(span["color"]), span["opacity"], span["dir"])
            for span in page.get_texttrace()
            for c in span["chars"] if not chr(c[0]).isspace()]


def glyph_boxes(page):
    # Project both PDFs onto the same PNG. The union of character boxes is a
    # diagnostic region. It is not an exact mask of glyph ink or its cause.
    w, h = page.rect.width, page.rect.height
    for span in page.get_texttrace():
        for code, _, _, (x0, y0, x1, y1) in span["chars"]:
            if not chr(code).isspace():
                yield x0 / w, y0 / h, x1 / w, y1 / h


def channel_error(diff, mask=None):
    hist = diff.histogram(mask)
    total = sum(hist)
    check(total > 0, "Empty PNG comparison region")
    error = sum((i % 256) * n for i, n in enumerate(hist)) / (255 * total)
    return dict(different_rgba=total - sum(hist[::256]), total_rgba=total, normalized_mae=error)


def compare_build21(paths, report):
    reference = json.loads((REFERENCE.parent / "build21" / "outputs.json").read_text(encoding="utf-8"))
    matches, differences = [], []
    for name, path in paths.items():
        mac = reference["publication" if name == "publish" else name]["v16"]
        check(mac["boardMm"] == report[name]["board_mm"], f"{name} Mac artboard size")
        check(mac["pngSize"] == list(report[name]["png_px"]), f"{name} Mac PNG size")
        digest = hashlib.sha256(path.with_suffix(".svg").read_bytes()).hexdigest()
        (matches if digest == mac["svg"] else differences).append(name)
    # The sampler reads pixels from the platform renderer. The photo scene
    # embeds a PNG. Report their SVG hashes separately, even when they differ.
    check(set(differences) <= {"design", "figures"}, f"Unexpected SVG differences {differences}")
    return dict(same_dimensions=len(paths), identical_svg=matches, different_svg=differences)


def compare_design(path):
    with ZipFile(path.with_suffix(".scidraw")) as archive:
        doc = json.loads(archive.read("document.json"))
    check(len(doc["pages"]) == 2, "Design board count")
    outline, circle, box = doc["nodes"]
    check(outline["type"] == "core.vector" and outline["flipX"] and outline["rotationDeg"] == 30
          and outline["skewDeg"] == 10, "Design outline transform")
    check(circle["frameMm"] == {"x": 82, "y": 19, "w": 27, "h": 27}
          and box["frameMm"] == {"x": 68, "y": 60, "w": 58, "h": 22}, "Design geometry")
    appearance = circle["overrides"]
    check(appearance["opacity"] == .84 and appearance["shadow"]["opacity"] == .28
          and appearance["gradient"]["angle"] == 60, "Design effect attributes")
    check(box["overrides"]["radiusMm"] == 5, "Rounded rectangle")
    svg = path.with_suffix(".svg").read_text(encoding="utf-8")
    check("<linearGradient" in svg and svg.count('transform="matrix(') >= 2
          and "fill=\"url(#grad-" in svg, "Missing vector gradient or transform")
    with pymupdf.open(path.with_suffix(".pdf")) as pdf, Image.open(path.with_suffix(".png")) as png:
        page = pdf[0]
        check(not page.get_images() and len(page.get_drawings()) >= 5, "Design must remain vector")
        # Render the independent PDF at the PNG's exact dimensions, avoiding
        # an extra pixel from differences between points and rounded pixels.
        scale = pymupdf.Matrix(png.width / page.rect.width, png.height / page.rect.height)
        bitmap = page.get_pixmap(matrix=scale, alpha=False)
        check((bitmap.width, bitmap.height) == png.size, "Design PDF bitmap size")
        drawn = Image.frombytes("RGB", png.size, bitmap.samples)
        mean = ImageStat.Stat(ImageChops.difference(png.convert("RGB"), drawn)).mean
        check(max(mean) < 1, f"Design PDF and PNG mean RGB error {mean}")
        # A missing gradient or a single wrong color can hide in a page mean.
        def pixel(x, y):
            xy = round(x * png.width / 156), round(y * png.height / 96)
            actual = png.getpixel(xy)[:3]
            check(max(abs(i - j) for i, j in zip(actual, drawn.getpixel(xy))) <= 4,
                  f"Design PDF color at {x}, {y} mm")
            return actual

        check(pixel(95, 23)[0] > pixel(95, 42)[0] + 30, "Gradient direction or contrast")
        fill = box["overrides"]["fill"]
        check(bytes(pixel(92, 70)) == bytes.fromhex(fill[1:]), "Sampled color was not preserved")
    return dict(sampled_fill=fill, pdf_vs_png_mean_rgb_255=mean)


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
            for field in ("type", "dashes", "even_odd", "lineCap", "fill_opacity", "stroke_opacity"):
                check(left[field] == right[field], f"Vector style {field}")
            for field in ("color", "fill"):
                check(rgb8(left[field]) == rgb8(right[field]), f"Vector {field} color")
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
        size_delta = max(abs(x[3] - y[3]) for x, y in zip(old, new))
        check(size_delta < .001, "Text point size")
        check(all(x[4:] == y[4:] for x, y in zip(old, new)), "Text color, opacity or direction")
        boxes = [*glyph_boxes(a), *glyph_boxes(b)]
        # Report horizontal changes independently. Font advances differ across systems.
        names = sorted({entry[3].split("+")[-1] for entry in b.get_fonts()})
    with Image.open(reference.with_suffix(".png")) as old_png, \
            Image.open(path.with_suffix(".png")) as new_png:
        check(old_png.size == new_png.size, "PNG reference dimensions")
        diff = ImageChops.difference(old_png.convert("RGBA"), new_png.convert("RGBA"))
        overall = channel_error(diff)
        check(overall["normalized_mae"] < .01, "Windows PNG mean absolute channel error exceeds its provisional limit")
        mask = Image.new("L", diff.size, 0)
        draw = ImageDraw.Draw(mask)
        for x0, y0, x1, y1 in boxes:
            draw.rectangle((floor(x0 * diff.width), floor(y0 * diff.height),
                            ceil(x1 * diff.width) - 1, ceil(y1 * diff.height) - 1), fill=255)
        inside = channel_error(diff, mask)
        outside = channel_error(diff, ImageChops.invert(mask))
        for field in ("different_rgba", "total_rgba"):
            check(inside[field] + outside[field] == overall[field], f"Incomplete PNG {field}")
    return dict(vector_max_mm=max_delta, glyph_x_max_mm=dx, baseline_max_mm=dy,
                text_size_max_pt=size_delta, fonts=names, **overall,
                inside_glyph_boxes=inside, outside_glyph_boxes=outside)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, help="Logs directory printed by test-windows.ps1")
    logs = parser.parse_args().logs
    paths = {name: artifacts(logs, name) for name in SCENARIOS}
    report = {name: inspect(path, name) for name, path in paths.items()}
    report["vs_mac_build21"] = compare_build21(paths, report)
    report["design_effects"] = compare_design(paths["design"])
    report["vs_archived_rust_mac"] = compare_handoff(paths["handoff"])
    print(json.dumps(report, indent=2))
