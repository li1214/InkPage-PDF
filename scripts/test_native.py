"""Replay actual egui inputs against a dedicated QA build, using only test files."""
from __future__ import annotations
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw
import pypdfium2 as pdfium
from pypdf import PdfReader, PdfWriter
from pypdf.generic import DictionaryObject, NameObject, RectangleObject

ROOT = Path(__file__).resolve().parents[1]
HERE = ROOT / "tests" / "replays"


def prepare(base):
    from reportlab.pdfgen.canvas import Canvas
    from reportlab.lib.pagesizes import A4
    from reportlab.pdfbase.ttfonts import TTFont
    from reportlab.pdfbase import pdfmetrics
    from reportlab.lib.pdfencrypt import StandardEncryption
    from reportlab.lib.colors import HexColor

    pdfmetrics.registerFont(TTFont("ReportSC", "assets/NotoSansSC-Regular.ttf"))
    c = Canvas(str(base / "独立排版-验收.pdf"), pagesize=A4)
    c.setTitle("Independent typesetting fixture")
    c.setFont("ReportSC", 21)
    c.setFillColor(HexColor("#147c74"))
    c.drawString(60, 760, "独立排版验收单")
    c.setFont("ReportSC", 14)
    c.drawString(60, 695, "客户名称")
    # Emulate print drivers that emit separate text objects for one customer name.
    c.drawString(170, 695, "青禾")
    c.drawString(198, 695, "工")
    c.drawString(212, 695, "作室")
    c.drawString(60, 640, "联系人")
    c.acroForm.textfield(name="contact", x=170, y=629, height=29, width=197,
                         value="Rachel 108", fontSize=11)
    c.drawImage("assets/icon.png", 400, 660, 90, 90, mask="auto")
    c.drawString(60, 575, "交付成果已核查")
    c.acroForm.checkbox(name="accepted", checked=True, x=205, y=572, size=14)
    c.showPage()
    c.setPageRotation(90)
    c.setFont("ReportSC", 18)
    c.drawString(70, 440, "第二页的旋转文字")
    c.save()
    c = Canvas(str(base / "需要密码.pdf"), pagesize=A4, encrypt=StandardEncryption("test-only"))
    c.drawString(80, 800, "Locked test page")
    c.save()

    # Reproduce the legacy drop regression on solid backgrounds at four
    # rotations. Pixels are later read back independently from the PDFs.
    image = Image.new("RGBA", (96, 64))
    draw = ImageDraw.Draw(image)
    draw.rectangle((0, 0, 31, 63), fill=(204, 51, 102, 255))
    draw.rectangle((32, 0, 63, 63), fill=(204, 51, 102, 128))
    image.save(base / "透明 图片.PNG")
    image.resize((5120, 2880), Image.Resampling.NEAREST).save(base / "5K 透明样本.png")
    Image.new("RGB", (96, 64), (20, 110, 180)).save(base / "照片.jpg")
    (base / "损坏图片.png").write_bytes(b"Bad image")
    for name, count, size in [("彩色底纹", 2, (600, 800)), ("非零裁切边距", 4, (700, 900))]:
        output = base / (name + ".pdf")
        canvas = Canvas(str(output), pagesize=size)
        for i in range(count):
            canvas.setFillColor(HexColor("#66cc99"))
            canvas.rect(0, 0, *size, stroke=0, fill=1)
            canvas.showPage()
        canvas.save()
        if count == 4:
            writer = PdfWriter(clone_from=output)
            for i, page in enumerate(writer.pages):
                page.cropbox = RectangleObject([51, 37, 651, 837])
                page.rotate(90 * i)
            writer.write(output)
    locked = PdfWriter(clone_from=base / "彩色底纹.pdf")
    locked.root_object[NameObject("/Perms")] = DictionaryObject()
    locked.write(base / "只读样本.pdf")
    long = Canvas(str(base / "long.pdf"), pagesize=(595, 842))
    for i in range(128):
        long.drawString(50, 741, f"Verification page {i + 1}")
        long.showPage()
    long.save()
    shutil.copyfile(ROOT / "assets/icon.png", base / "logo.png")
    shutil.copyfile(ROOT / "assets/sample.pdf", base / "sample.pdf")
    for ext in ["bmp", "gif", "webp", "avif"]:
        image.convert("RGB").save(base / ("test." + ext))


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def fingerprint(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_plan(program, root, commands):
    (root / "plan.json").write_text(json.dumps(commands, ensure_ascii=False), encoding="utf-8")
    env = dict(os.environ, INKPAGE_QA_DIR=str(root))
    print(f"Running {len(commands)} inputs in {root.name}", flush=True)
    with (root / "app.log").open("wb") as log:
        app = subprocess.run([program], cwd=ROOT, env=env, stdout=log, stderr=log,
                             timeout=540 if sys.platform == "win32" else 180)
    if app.returncode or not (root / "pass.json").is_file():
        print((root / "app.log").read_text(encoding="utf-8", errors="replace")[-2500:])
        if (root / "fail.json").exists():
            print(read(root / "fail.json"))
        raise RuntimeError(f"Desktop verification failed ({app.returncode})")
    print("PASS", len(commands), "steps in", root.name, flush=True)


def pixels(page, y, xs):
    rendered = page.render(scale=1).to_pil().convert("RGB")
    expected = [(204, 51, 102), (153, 127, 127), (102, 204, 153)]
    for x, expect in zip(xs, expected):
        pixel = rendered.getpixel((x, y))
        assert max(abs(a - b) for a, b in zip(pixel, expect)) <= 3, (x, y, pixel, expect)


def check_primary(base):
    project = read(base / "报价修订.inkpage")
    assert project["version"] == 1 and project["format"] == "inkpage-project"
    page = project["pages"][0]
    assert page["removed"] == [12]
    assert Counter(m["kind"] for m in page["marks"]) == {
        "text": 2, "highlight": 1, "rectangle": 1, "arrow": 1, "pen": 1, "signature": 1, "image": 1}
    for name, pages in [("核对结果", 3), ("提取页面", 2), ("合并旋转", 6)]:
        path = base / (name + ".pdf")
        doc = PdfReader(path)
        assert len(doc.pages) == pages
        if pages == 6:
            assert doc.pages[1].rotation == 90
            assert "交付确认单" in doc.pages[4].extract_text()
            assert not doc.pages[3].extract_text().strip()
        if pages == 2:
            assert "交付确认单" in doc.pages[0].extract_text()
        index = 1 if pages == 2 else 0
        with pdfium.PdfDocument(path) as second:
            for text in (doc.pages[index].extract_text(), second[index].get_textpage().get_text_range()):
                assert "山川生活馆" in text and "2026.09.16" in text
                assert "栖岸生活馆" not in text
    assert "快捷键验证" in PdfReader(base / "print.pdf").pages[0].extract_text()
    log = (base / "app.log").read_bytes()
    if sys.platform == "darwin":
        assert b"INKPAGE_QA_PRINT_CANCEL" in log
    if sys.platform == "win32":
        assert b"INKPAGE_QA_PRINT_CANCEL" in log or b"INKPAGE_QA_NO_PRINTER" in log, log[-500:]
        print("Print dialog cancelled" if b"INKPAGE_QA_PRINT_CANCEL" in log
              else "No printer on runner. Checking the GDI memory surface only.", flush=True)
        with Image.open(base / "gdi.png") as surface:
            # The new A4 page is white except for the unsaved text at (70, 200).
            pixels = surface.convert("RGB").crop((60, 175, 360, 275))
            assert pixels.convert("L").getextrema()[0] < 160, "Missing printed text"


def check_more(base):
    reader = PdfReader(base / "表单.pdf")
    assert len(reader.pages) == 2 and reader.pages[1].rotation == 90
    fields = reader.get_fields()
    assert fields["contact"]["/V"] == "Rachel 108" and fields["accepted"]["/V"] == "/Yes"
    widgets = [a.get_object() for a in reader.pages[0]["/Annots"]]
    assert len(widgets) == 2
    for item in widgets:
        assert item["/Subtype"] == "/Widget" and item["/AP"]["/N"]
        assert item["/V"] == fields[item["/T"]]["/V"]
    text = "".join(reader.pages[0].extract_text().split())
    assert "青禾设计部" in text and "工作室" not in text
    images = read(base / "透明工程.inkpage")["pages"]
    first, other = images[0]["marks"][0], images[1]["marks"]
    assert abs(first["x"] - 144) < 0.05 and abs(first["y"] - 504) < 0.05
    assert first["image"].startswith("data:image/png;base64,")
    assert len(other) == 3 and other[0]["image"].startswith("data:image/jpeg;base64,")
    assert all(m["turn"] == 90 for m in other)
    assert other[2]["x"] < other[1]["x"] and other[2]["y"] < other[1]["y"]
    assert other[1]["x"] + other[1]["width"] == 800
    assert other[1]["y"] + other[1]["height"] == 600
    with pdfium.PdfDocument(base / "透明导出.pdf") as doc:
        pixels(doc[0], 536, [160, 192, 224])
    with pdfium.PdfDocument(base / "四向裁切导出.pdf") as doc:
        for i, page in enumerate(doc):
            rect = read(base / f"turn{i * 90}.json")["last"]
            assert abs(rect["x"] + rect["width"]/2 - 290) < 0.05
            assert abs(rect["y"] + rect["height"]/2 - 295) < 0.05
            pixels(page, 295, [190, 290, 385])


def test(program, out):
    for name in ["editor", "documents", "recovery", "images"]:
        root = Path(tempfile.mkdtemp(prefix=name + "-", dir=out))
        prepare(root)
        old = {path: fingerprint(path) for path in root.glob("*.pdf")}
        commands = read(HERE / (name + ".json"))
        run_plan(program, root, commands)
        assert all(fingerprint(path) == digest for path, digest in old.items())
        if name == "editor":
            check_primary(root)
        if name == "documents":
            check_more(root)
        if name == "images":
            assert len(PdfReader(root / "图片格式.pdf").pages[0].images) >= 5
    if sys.platform == "darwin":
        root = Path(tempfile.mkdtemp(prefix="mac-", dir=out))
        tool = root / "check"
        subprocess.run(["xcrun", "clang", "-fobjc-arc", "tests/mac-text.m", "-o", tool,
                        "-framework", "Cocoa", "-framework", "PDFKit", "-framework", "CoreText",
                        "-framework", "CoreGraphics"], check=True)
        subprocess.run([tool, root / "系统排版.pdf"], check=True)
        prepare(root)
        run_plan(program, root, read(HERE / "apple.json"))
        assert b"INKPAGE_QA_FILE_URL_DROP" in (root / "app.log").read_bytes()
        with pdfium.PdfDocument(root / "系统拖放.pdf") as doc:
            pixels(doc[0], 536, [160, 192, 224])
        subprocess.run([tool, root / "苹果改字.pdf", "check"], check=True)
        assert "文件菜单打印验证" in PdfReader(root / "print.pdf").pages[0].extract_text()
    print("PASS  Original preservation, independent readers, form tree, image alpha, print data and page order")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("program", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "test-results" / "desktop")
    args = parser.parse_args()
    os.chdir(ROOT)
    args.output.mkdir(parents=True, exist_ok=True)
    test(args.program.resolve(), args.output.resolve())
