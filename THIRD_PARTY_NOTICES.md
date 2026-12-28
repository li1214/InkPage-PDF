# Third-party notices

InkPage PDF's own code is licensed under the [MIT license](LICENSE). Its distribution includes third-party software, fonts and resources under their respective licenses.

## Source adaptations

[ShizukuIchi/pdf-editor](https://github.com/ShizukuIchi/pdf-editor/tree/3cd52d8405966443a67f2ac38aca6921df5e3bf9), copyright (c) 2020 ShizukuIchi, [MIT](licenses/ShizukuIchi-pdf-editor.txt).

- The canvas and overlay in `src/ui/Paper.tsx` adapt `src/PDFPage.svelte` for React and add text selection, source editing, rotation and interaction handles.
- The vector stroke representation and local coordinate normalization in `src/core/ink.ts` adapt `src/DrawingCanvas.svelte`.
- Ordered embedding in `src/core/export.ts` adapts `src/utils/PDF.js`. The desktop writer also handles source-object removal, page operations, rotated crop boxes and subset fonts.

## Distributed components

| Component | License and notes |
| --- | --- |
| [pdf-lib](https://github.com/Hopding/pdf-lib) and [@pdf-lib/fontkit](https://github.com/Hopding/fontkit) | MIT. See also [fontkit license](licenses/fontkit.txt) and the bundled licenses for standard-fonts, upng, pako and tslib. |
| [PDF.js](https://github.com/mozilla/pdf.js) | Apache-2.0. The worker and renderer are distributed with auxiliary CMaps, standard fonts, ICC profiles and WebAssembly modules. Their accompanying notices are retained in the corresponding resource directories. |
| [@embedpdf/pdfium](https://github.com/embedpdf/embed-pdf-viewer) | MIT wrapper. The PDFium build includes code under the BSD and other licenses. The distribution includes the package's LICENSE and LICENSE.pdfium. |
| [React and React DOM](https://github.com/facebook/react) | MIT, including Scheduler. |
| [Lucide](https://github.com/lucide-icons/lucide) | ISC and MIT for the underlying Feather portions. |
| [Electron](https://github.com/electron/electron) | MIT. Electron's own Chromium and third-party notices accompany the runtime. |
| [Noto Sans SC](https://github.com/google/fonts/tree/main/ofl/notosanssc) | [SIL Open Font License 1.1](licenses/NotoSansSC-OFL.txt), copyright 2014–2021 Adobe. A static regular face is generated from the variable font. The font and derived font files remain under the OFL. |

The lockfile pins dependency versions. The build copies runtime license texts into `out/licenses` and includes this document in the application archive. For the font, `scripts/prepare-font.py` pins the input by SHA-256, instantiates weight 400 and uses four-byte glyph alignment for reliable PDF subsetting. The regular face is checked in so the application and normal builds need no font download.
