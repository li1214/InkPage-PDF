import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { PDFDocument, rgb, degrees } from 'pdf-lib'
import fontkit from '@pdf-lib/fontkit'
import { initialize } from '../src/core/pdfium'
import { blankPage } from '../src/core/model'
export async function engine() {
  const wasm = await readFile('node_modules/@embedpdf/pdfium/dist/pdfium.wasm')
  return initialize(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength) as ArrayBuffer)
}
test('extract, remove and reopen individual bilingual text objects on a rotated, cropped page', async () => {
  const pdf = await PDFDocument.create()
  pdf.registerFontkit(fontkit)
  const font = await pdf.embedFont(await readFile('assets/NotoSansSC-Regular.ttf'), { subset: true })
  const page = pdf.addPage([560, 750])
  page.setCropBox(20, 30, 500, 700)
  page.setRotation(degrees(90))
  page.drawRectangle({ x: 25, y: 480, width: 250, height: 35, color: rgb(0.2, 0.8, 0.5) })
  page.drawText('原稿金额 1286', { x: 45, y: 490, size: 16, font, color: rgb(0.2, 0.4, 0.6) })
  page.drawText('Keep this text', { x: 45, y: 430, size: 12 })
  page.drawText('保留第二行', { x: 45, y: 380, size: 12, font })
  const data = await pdf.save()
  const api = await engine()
  const p = { ...blankPage(), width: 500, height: 700, left: 20, bottom: 30 }
  const before = api.inspect(data, p)
  assert.deepEqual(
    before.map((r) => r.text),
    ['原稿金额 1286', 'Keep this text', '保留第二行'],
  )
  assert.equal(before[0].x, 25)
  assert.equal(before[0].y, 224)
  assert.equal(before[0].color, '#336699')
  assert.equal(before[0].size, 16)
  const bytes = api.remove(data, [{ index: 0, removed: [before[0].index, before[2].index] }])
  const after = api.inspect(bytes, p)
  assert.deepEqual(
    after.map((r) => r.text),
    ['Keep this text'],
  )
  assert.equal(api.inspect(data, p).length, 3)
  assert.equal((await PDFDocument.load(bytes)).getPage(0).getRotation().angle, 90)
  assert.throws(() => api.remove(data, [{ index: 0, removed: [0] }]), /原文字对象/)
})
