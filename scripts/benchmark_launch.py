"""Interleave warm starts on macOS. The probe only watches the child PID tree."""
import argparse
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def measure(probe, app, root):
    executable = app / "Contents/MacOS/InkPage PDF"
    with tempfile.TemporaryDirectory(dir=root) as profile:
        row = subprocess.run([probe, executable, profile, ""], capture_output=True, text=True,
                             timeout=45, check=True,
                             env=dict(os.environ, INKPAGE_MEASURE_FOOTPRINT="1"))
        print(app, row.stdout.strip().replace("\n", ", "), flush=True)
        ms = float(re.search(r"LAUNCH ([\d.]+)", row.stdout)[1])
        memory = re.search(r"PHYSICAL ([\d.]+) MiB  processes=(\d+)", row.stdout)
        assert int(memory[2]) > 0 and float(memory[1]) > 0
        return {"window_ms": ms, "footprint_mib": float(memory[1]), "processes": int(memory[2])}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("apps", nargs="+", type=Path)
    parser.add_argument("--rounds", type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("The first trial will be excluded. Pass --rounds 2 or higher.")
    if subprocess.run(["pgrep", "-x", "InkPage PDF"], stdout=subprocess.DEVNULL).returncode == 0:
        raise SystemExit("An InkPage window is already open. No measurements taken.")
    out = ROOT / "test-results"
    out.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="launch-", dir=out))
    print(root, flush=True)
    probe = root / "probe"
    subprocess.run(["xcrun", "clang", "-fobjc-arc", ROOT / "tests/mac-launch.m", "-o", probe,
                    "-framework", "Cocoa", "-framework", "CoreGraphics"], check=True)
    records = [[] for _ in args.apps]
    for n in range(args.rounds):
        order = list(range(len(records)))
        if n % 2:
            order.reverse()
        for i in order:
            records[i].append(measure(probe, args.apps[i].resolve(), root))
            time.sleep(0.4)
        (root / "trials.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
    summary = [{key: median(sample[key] for sample in row[1:]) for key in row[0]} for row in records]
    (root / "medians.json").write_text(json.dumps(summary, indent=2), encoding="utf-8")
    print("Warm medians after excluding the first trial", summary, flush=True)
