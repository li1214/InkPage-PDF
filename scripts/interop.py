"""Optional independent fixture / export checks using ReportLab, pypdf and PDFium."""
from pathlib import Path
import sys

base = Path("test-results")
base.mkdir(exist_ok=True)


def prepare():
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


def check_prints(root):
    import pypdfium2 as pdfium
    from PIL import ImageChops, ImageStat

    for label, reference in [("编辑结果", "核对结果"), ("合并旋转", "合并旋转"),
                             ("透明图片", "拖入图片"), ("只读原件", "只读样本")]:
        # Compare the unsaved print job to the normal export, page by page.
        # This catches wrong rotations, missing marks and blank plugin output.
        with pdfium.PdfDocument(root / f"打印-{label}.pdf") as actual, \
             pdfium.PdfDocument(root / f"{reference}.pdf") as expected:
            assert len(actual) == len(expected)
            for i in range(len(actual)):
                page = actual[i]
                proof = page.render(scale=1).to_pil().convert("RGB")
                original = expected[i].render(scale=1).to_pil().convert("RGB")
                assert proof.size == original.size, (label, i, proof.size, original.size)
                delta = ImageStat.Stat(ImageChops.difference(proof, original))
                assert max(delta.mean) < 1, (label, i, delta.mean)
                if label == "编辑结果" and i == 0:
                    text = page.get_textpage().get_text_range()
                    assert "山川生活馆" in text and "2026.09.16" in text and "栖岸生活馆" not in text
                    proof.save(root / "print-proof.png")
                if label == "透明图片" and i == 0:
                    assert proof.getpixel((224, 536)) == (102, 204, 153)
    with pdfium.PdfDocument(root / "打印-空白起稿.pdf") as blank:
        assert "快捷键验证" in blank[0].get_textpage().get_text_range()
    print("PASS  Independent print comparison: text, annotations, signatures, images, rotations and page order")


def check():
    import pypdfium2 as pdfium
    from pypdf import PdfReader

    path = base / "独立排版-保存.pdf"
    reader = PdfReader(path)
    assert len(reader.pages) == 2 and reader.pages[1].rotation == 90
    fields = reader.get_fields()
    assert fields["contact"]["/V"] == "Rachel 108"
    assert fields["accepted"]["/V"] == "/Yes"
    widgets = [a.get_object() for a in reader.pages[0]["/Annots"]]
    assert len(widgets) == 2
    for w in widgets:
        assert w["/Subtype"] == "/Widget"
        assert w["/V"] == fields[w["/T"]]["/V"]
        assert w["/AP"]["/N"]
    doc = pdfium.PdfDocument(path)
    for text in [reader.pages[0].extract_text(), doc[0].get_textpage().get_text_range()]:
        assert "青禾设计部" in text and "工作室" not in "".join(text.split())
        assert text.count("青禾") == 1 and "客户名称" in text
    doc.init_forms()
    doc[0].render(scale=1.2, may_draw_forms=True).to_pil().save(base / "independent.png")
    primary = base / "核对结果.pdf"
    if primary.exists():
        for text in [PdfReader(primary).pages[0].extract_text(),
                     pdfium.PdfDocument(primary)[0].get_textpage().get_text_range()]:
            assert "栖岸生活馆" not in text
            assert "山川生活馆" in text and "2026.09.16" in text
        assert len(PdfReader(base / "提取页面.pdf").pages) == 2
        check_prints(base)
        merged = PdfReader(base / "合并旋转.pdf")
        assert len(merged.pages) == 6 and merged.pages[1].rotation == 90
    dropped = base / "拖入图片.pdf"
    if dropped.exists():
        page = pdfium.PdfDocument(dropped)[0]
        image = page.render(scale=1).to_pil().convert("RGB")
        for x, expected in [(160, (204, 51, 102)), (192, (153, 127, 127)), (224, (102, 204, 153))]:
            assert max(abs(a - b) for a, b in zip(image.getpixel((x, 536)), expected)) <= 3
        image.save(base / "drop-alpha-render.png")
        print("PASS  PDFium rendered opaque, half-transparent and clear PNG pixels at the drop position")
    print("PASS  Independent text extraction, page geometry, AcroForm tree, values and widget appearances")


if __name__ == "__main__":
    {"prepare": prepare, "check": check}[sys.argv[1]]()
