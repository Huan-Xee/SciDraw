"""Check what Finder will open on the finished read-only disk image."""
from pathlib import Path
import os
import plistlib
import re
import sys
from ds_store import DSStore


def require(condition, message):
    if not condition:
        raise SystemExit(message)


root = Path(sys.argv[1])
contents = root / "SciDraw.app" / "Contents"
visible = sorted(p.name for p in root.iterdir() if not p.name.startswith("."))
require(visible == ["Applications", "SciDraw.app"], f"Unexpected visible files {visible}")
require(os.readlink(root / "Applications") == "/Applications", "Invalid Applications link")
with DSStore.open(str(root / ".DS_Store"), "r") as store:
    options = store["."]["icvp"]
    bounds = store["."]["bwsp"]["WindowBounds"]
    size = [int(v) for v in re.findall(r"-?\d+", bounds)][-2:]
    positions = {name: store[name]["Iloc"] for name in visible}
    require(size == [560, 372], f"Unexpected window size {bounds}")
    require(options["iconSize"] == 96, "Unexpected Finder icon size")
    require(options["backgroundType"] == 2 and options["backgroundImageAlias"], "Missing background")
    require(positions == {"SciDraw.app": (146, 170), "Applications": (414, 170)},
            f"Icons do not line up with the arrow {positions}")

info = plistlib.loads((contents / "Info.plist").read_bytes())
expected = {"zh-Hans", "zh-Hant", "en", "fr", "es", "de", "ja"}
require(info["CFBundleShortVersionString"] == sys.argv[2], "Version mismatch")
require(set(info["CFBundleLocalizations"]) == expected, "Incomplete locale list")
for code in expected:
    resource = Path(f"{code}.lproj") / "InfoPlist.strings"
    require((contents / "Resources" / resource).read_bytes() ==
            (Path("resources/localizations") / resource).read_bytes(),
            f"Missing or outdated resource {code}")
print("Finder layout OK", size, positions, "build", info["CFBundleVersion"], sorted(expected))
