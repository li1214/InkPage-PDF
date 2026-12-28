"""Measure completed UI operations with the QA build. Never touch user files."""
import argparse
import json
from pathlib import Path
import statistics
import tempfile
from test_native import ROOT, prepare, read, run_plan
from pypdf import PdfReader


def plan():
    steps = [["expect", {"sample_ready": True}], ["wait", 5]]
    for filename in ["sample.pdf", "long.pdf"]:
        steps += [["drop", [filename], ["window", 420, 310]],
                  ["timed", filename, 1], ["wait", 8]]
    steps += [["expect", {"pages": 128}]]
    for name, keys, last in [
        ("fast_forward_64", ["PageDown"] * 64, 65),
        ("fast_reverse_64", ["PageUp"] * 64, 1),
        ("zoom_20", ["Mod+Equals", "Mod+Minus"] * 10, 1),
    ]:
        # Allow skipped intermediate rasterizations, but not a stale final page.
        steps += [["timer"], ["series", keys], ["wait", 1],
                  ["expect", {"index": last, "ready": True}], ["measure", name], ["wait", 6]]
    # Separate test: every single page must supply its own exact-resolution surface.
    for page in range(2, 66):
        steps += [["key", "PageDown"], ["timed", f"exact-{page}", page]]
    steps += [
        ["drop", ["透明 图片.PNG"], ["pdf", 180, 440]],
        ["expect", {"marks": 1, "picked": "图片", "busy": False}],
        ["state", "before.json"], ["timer"], ["series", ["ArrowRight"] * 80],
        ["wait", 1], ["measure", "move_80"], ["state", "moved.json"],
        ["timer"], ["series", ["Mod+Z"] * 80],
        ["expect", {"undo": False, "redo": True}], ["measure", "undo_80"], ["state", "back.json"],
        ["timer"], ["series", ["Mod+Shift+Z"] * 80],
        ["expect", {"undo": True, "redo": False}], ["measure", "redo_80"],
        ["state", "again.json"], ["save", "result.pdf"], ["key", "Mod+Shift+S"],
        ["timed", "export", 65], ["wait", 2],
    ]
    return steps


def trial(exe, root):
    (root / "pass.json").unlink(missing_ok=True)
    run_plan(exe, root, plan())
    before, moved, back, again = (read(root / f"{key}.json")["last"]
                                   for key in ["before", "moved", "back", "again"])
    assert abs(moved["x"] - before["x"] - 80) < 0.01
    assert before == back and moved == again
    doc = PdfReader(root / "result.pdf")
    assert len(doc.pages) == 128 and len(doc.pages[64].images) == 1
    rows = read(root / "pass.json")
    exact = [row["ms"] for row in rows if row["name"].startswith("exact-")]
    assert len(exact) == 64
    data = {r["name"]: round(r["ms"], 2) for r in rows
            if r["name"] != "home" and not r["name"].startswith("exact-")}
    data["single_page_p50"] = round(statistics.median(exact), 2)
    data["single_page_p95"] = round(sorted(exact)[60], 2)
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("program", type=Path, help="Release build with --features qa")
    parser.add_argument("--rounds", type=int, default=8)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("At least two rounds are required. The first round is excluded.")
    out = ROOT / "test-results"
    out.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="performance-", dir=out))
    print(root, flush=True)
    prepare(root)
    rows = []
    for i in range(args.rounds):
        rows.append(trial(args.program.resolve(), root))
        (root / "trials.json").write_text(json.dumps(rows, indent=2), encoding="utf-8")
        print(i + 1, rows[-1], flush=True)
    stats = {k: round(statistics.median(r[k] for r in rows[1:]), 2) for k in rows[0]}
    (root / "medians.json").write_text(json.dumps(stats, indent=2), encoding="utf-8")
    print("Median of individual trial metrics in ms (excluding first trial)", stats, flush=True)
