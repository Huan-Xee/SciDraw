"""Check the version shipped by both desktop builds with Python 3 and Cargo."""
import json
import plistlib
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "apps/desktop"


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def main():
    # Use Cargo to resolve inherited workspace versions without fetching crates.
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
        cwd=ROOT,
    ))
    versions = {p["name"]: p["version"] for p in metadata["packages"]}
    expected = versions["scidraw-desktop"]
    if "scidraw-cli" not in versions:
        raise SystemExit("Missing scidraw-cli workspace member")
    lock = read_json(DESKTOP / "package-lock.json")
    versions.update({
        "package.json": read_json(DESKTOP / "package.json")["version"],
        "package-lock.json": lock["version"],
        "package-lock.json packages['']": lock["packages"][""]["version"],
        "tauri.conf.json": read_json(DESKTOP / "src-tauri/tauri.conf.json")["version"],
        "Info.plist": plistlib.loads((ROOT / "resources/Info.plist").read_bytes())[
            "CFBundleShortVersionString"
        ],
    })
    for platform in ("macos", "windows"):
        config = DESKTOP / f"src-tauri/tauri.{platform}.conf.json"
        if config.is_file():
            versions[config.name] = read_json(config).get("version", expected)
    conflicts = [f"{name} = {version!r}" for name, version in versions.items()
                 if version != expected]
    if conflicts:
        raise SystemExit(f"Expected SciDraw {expected} from scidraw-desktop:\n" +
                         "\n".join(conflicts))
    print(f"SciDraw {expected} · macOS / Windows · {len(versions)} version checks passed")


if __name__ == "__main__":
    main()
