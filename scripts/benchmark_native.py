"""Measure completed UI operations with the QA build. Never touch user files."""
import argparse
import json
from pathlib import Path
import statistics
import tempfile
from test_native import ROOT, prepare, read, run_plan
from pypdf import PdfReader


def make_statement(root, scans):
    """Generate 128 distinct Chinese statements as text or full-page JPEG scans."""
    from io import BytesIO
    from reportlab.lib.utils import ImageReader
    from reportlab.pdfgen.canvas import Canvas
    import pypdfium2 as pdfium

    statements = root / ("statements.pdf" if scans else "long.pdf")
    doc = Canvas(str(statements), pagesize=(595, 842), invariant=1)
    doc.setTitle("Synthetic benchmark data")
    for i in range(128):
        doc.setFillColorRGB(0.04, 0.39, 0.38)
        doc.setFont("ReportSC", 17)
        doc.drawString(39, 783, "月度往来对账单")
        doc.setFont("ReportSC", 10)
        doc.drawRightString(554, 783, f"示例文档    第 {i+1} 页 / 共 128 页")
        doc.setStrokeColorRGB(0.72, 0.77, 0.8)
        doc.setLineWidth(0.45)
        for column in [39, 128, 244, 362, 422, 485, 555]:
            doc.line(column, 129, column, 749)
        total = 0
        for r in range(31):
            y = 749 - 20 * r
            doc.line(39, y, 555, y)
            if r:
                serial = 30 * i + r
                count = 5 + serial % 47
                amount = 20 + serial % 13
                total += count * amount
                values = [f"09-{r:02}", f"QY-{serial:06}", f"示例商品 {serial % 41:02}",
                          str(count), str(amount), f"{amount * count:.2f}"]
            else:
                values = ["日期", "送货单号", "项目名称", "数量", "单价", "金额"]
            doc.setFillColorRGB(0.14, 0.2, 0.26)
            for x, value in zip([46, 135, 251, 369, 429, 492], values):
                doc.drawString(x, y - 14, value)
        doc.line(39, 129, 555, 129)
        doc.drawRightString(550, 107, f"本页合计    {total:.2f} 元")
        doc.drawString(39, 60, "签字确认")
        doc.showPage()
    doc.save()
    if not scans:
        return
    doc = Canvas(str(root / "long.pdf"), pagesize=(595, 842), invariant=1)
    doc.setTitle("Synthetic image-only statements")
    with pdfium.PdfDocument(statements) as pages:
        for page in pages:
            encoded = BytesIO()
            page.render(scale=2).to_pil().convert("RGB").save(encoded, format="JPEG", quality=85)
            encoded.seek(0)
            doc.drawImage(ImageReader(encoded), 0, 0, width=595, height=842)
            doc.showPage()
            page.close()
    doc.save()


def plan():
    steps = [["expect", {"sample_ready": True}], ["wait", 5]]
    for filename in ["sample.pdf", "long.pdf"]:
        steps += [["drop", [filename], ["window", 420, 310]],
                  ["timed", filename, 1], ["wait", 8]]
    steps += [["expect", {"pages": 128}], ["state", "initial.json"]]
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


def trial(exe, root, workload):
    (root / "pass.json").unlink(missing_ok=True)
    (root / "result.pdf").unlink(missing_ok=True)
    run_plan(exe, root, plan())
    before, moved, back, again = (read(root / f"{key}.json")["last"]
                                   for key in ["before", "moved", "back", "again"])
    initial = read(root / "initial.json")
    final = read(root / "before.json")
    assert abs(initial["scale"] - final["scale"]) < 1e-5, (initial["scale"], final["scale"])
    assert abs(moved["x"] - before["x"] - 80) < 0.01
    assert before == back and moved == again
    doc = PdfReader(root / "result.pdf")
    assert len(doc.pages) == 128
    assert len(doc.pages[64].images) == (2 if workload == "scans" else 1)
    if workload == "statements":
        assert "QY-001921" in doc.pages[64].extract_text()
    if workload == "scans":
        assert len(doc.pages[0].images) == 1 and len(doc.pages[-1].images) == 1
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
    parser.add_argument("--workload", choices=["text", "statements", "scans"], default="text")
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("At least two rounds are required. The first round is excluded.")
    out = ROOT / "test-results"
    out.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix=f"performance-{args.workload}-", dir=out))
    print(root, flush=True)
    prepare(root)
    if args.workload != "text":
        make_statement(root, args.workload == "scans")
    size = (root / "long.pdf").stat().st_size
    print(args.workload, size, "bytes", flush=True)
    rows = []
    for i in range(args.rounds):
        rows.append(trial(args.program.resolve(), root, args.workload))
        (root / "trials.json").write_text(json.dumps(rows, indent=2), encoding="utf-8")
        print(i + 1, rows[-1], flush=True)
    stats = {k: round(statistics.median(r[k] for r in rows[1:]), 2) for k in rows[0]}
    (root / "medians.json").write_text(json.dumps(stats, indent=2), encoding="utf-8")
    print("Median of individual trial metrics in ms (excluding first trial)", stats, flush=True)
