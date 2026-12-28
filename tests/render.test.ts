import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { init } from '@embedpdf/pdfium'
import { exportPdf } from '../src/core/export'
import { blankBook, uid } from '../src/core/model'

test('every Chinese glyph paints ink after subsetting, independent of ToUnicode text extraction', async () => {
  const book = blankBook()
  const page = book.pages[0]
  const chars = '青屿设计服务报价单示例文档中文编辑器兰州金额签名'
  const size = 20,
    x = 20,
    y = 20
  page.marks = [
    {
      id: uid(),
      kind: 'text',
      turn: 0,
      x,
      y,
      color: '#000000',
      weight: 2,
      size,
      text: chars,
      width: chars.length * size,
      height: 24,
    },
  ]
  const data = await exportPdf(book, {
    font: () => readFile('assets/NotoSansSC-Regular.ttf'),
    remove: async (b) => b,
  })
  const a = await init({
    wasmBinary: new Uint8Array(await readFile('node_modules/@embedpdf/pdfium/dist/pdfium.wasm')).buffer,
    thisProgram: 'pixel-test',
  } as Parameters<typeof init>[0])
  a.PDFiumExt_Init()
  const ptr = a.pdfium.wasmExports.malloc(data.length)
  a.pdfium.HEAPU8.set(data, ptr)
  const doc = a.FPDF_LoadMemDocument(ptr, data.length, ''),
    p = a.FPDF_LoadPage(doc, 0)
  const w = 1191,
    h = 1684,
    bmp = a.FPDFBitmap_Create(w, h, 0)
  try {
    a.FPDFBitmap_FillRect(bmp, 0, 0, w, h, 0xffffffff)
    a.FPDF_RenderPageBitmap(bmp, p, 0, 0, w, h, 0, 0)
    const first = a.FPDFBitmap_GetBuffer(bmp),
      stride = a.FPDFBitmap_GetStride(bmp)
    for (let i = 0; i < chars.length; i++) {
      let dark = 0
      for (let j = 2 * y; j < 2 * (y + size + 3); j++)
        for (let k = 2 * (x + i * size) + 2; k < 2 * (x + (i + 1) * size) - 2; k++)
          if (a.pdfium.HEAPU8[first + j * stride + 4 * k] < 170) dark++
      assert.ok(dark > 90, chars[i] + ' failed to render: ' + dark + ' ink pixels')
    }
  } finally {
    a.FPDFBitmap_Destroy(bmp)
    a.FPDF_ClosePage(p)
    a.FPDF_CloseDocument(doc)
    a.pdfium.wasmExports.free(ptr)
  }
})
