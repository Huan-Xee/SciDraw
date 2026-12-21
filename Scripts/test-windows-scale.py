"""Compare workspace and design edits at four isolated WebView2 pixel ratios."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "target" / "debug" / "scidraw-desktop.exe"
UUID = re.compile(r"\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b")


def comparable(folder):
    """Replace only generated UUIDs, preserving reference identity and array order."""
    ids = {}

    def identify(match):
        return str(ids.setdefault(match[0], len(ids)))

    result = {}
    with ZipFile(folder / "roundtrip.scidraw") as archive:
        for name in ("document.json", "styles.json", "resources.lock.json"):
            raw = json.loads(archive.read(name))
            result[name] = UUID.sub(identify, json.dumps(raw, sort_keys=True))
    for suffix in ("svg", "png", "pdf"):
        result[suffix] = (folder / ("roundtrip." + suffix)).read_bytes()
    return result


def verify(root, scenario, scale):
    env = os.environ.copy()
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(root / f"webview-{scenario}-{scale}")
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = f"--force-device-scale-factor={scale}"
    log = root / f"{scenario}-{scale}.log"
    with log.open("wb") as out:
        run = subprocess.run([str(APP), f"--qa-{scenario}"], cwd=ROOT, env=env,
                             stdout=out, stderr=subprocess.STDOUT, timeout=130, check=False)
    output = log.read_text(encoding="utf-8")
    client = re.search(r"^QA client (.+)$", output, re.M)
    actual = re.search(r"^QA scale ([\d.]+) viewport 1280 canvas ([\d.]+)$", output, re.M)
    if (run.returncode or not client or not actual or float(actual[1]) != scale
            or f"SciDraw QA PASS {scenario}-ok" not in output):
        raise RuntimeError(f"Unexpected viewport or failed scenario at {scale}. Inspect {log}")
    print(f"Verified {scenario} at {scale}x, viewport 1280 CSS pixels, canvas {actual[2]}", flush=True)
    return {"canvasWidth": float(actual[2]), **comparable(Path(client[1]))}


if __name__ == "__main__":
    if not APP.exists():
        raise SystemExit("Build the Windows debug editor first.")
    base = ROOT / "target" / "windows-qa"
    base.mkdir(parents=True, exist_ok=True)
    report = Path(tempfile.mkdtemp(prefix="scale-", dir=base))
    print(f"Logs {report}", flush=True)
    for item in ("workspace", "design"):
        reference = verify(report, item, 1)
        for factor in (1.25, 1.5, 2):
            artifacts = verify(report, item, factor)
            for field, expected in reference.items():
                if artifacts[field] != expected:
                    raise ValueError(f"{item} {field} changed at {factor}x")
    print("Stable normalized project, resources, styles and byte-identical SVG, PDF and PNG.")
