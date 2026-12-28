"""Regenerate the bundled desktop face, using a local Google Fonts source TTF."""
import hashlib
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

source = Path(sys.argv[1])
expected = "a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da"
if hashlib.sha256(source.read_bytes()).hexdigest() != expected:
    raise ValueError("Unexpected font source, verify version and licensing first")
font = TTFont(source, recalcTimestamp=False)
instantiateVariableFont(font, {"wght": 400}, inplace=True, updateFontNames=True)
# The short loca format stores offsets divided by two. The subsetter in
# @pdf-lib/fontkit copies glyph bytes unchanged and may switch to short loca.
# Align every glyph in the *source* face, including unused Chinese glyphs.
font["glyf"].padding = 4
out = Path("assets/NotoSansSC-Regular.ttf")
font.save(out)
assert all(offset % 4 == 0 for offset in TTFont(out)["loca"].locations)
print("Static Noto Sans SC", hashlib.sha256(out.read_bytes()).hexdigest())
