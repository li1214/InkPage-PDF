import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { PDFDocument, PDFName, rgb, degrees } from 'pdf-lib'
import fontkit from '@pdf-lib/fontkit'
import { editableRuns } from '../src/core/textRuns'
import { initialize } from '../src/core/pdfium'
import { blankBook, clonePage, changeFrame, parseRange, uid, type Mark, type Turn } from '../src/core/model'
import { inspectPdf, joinBooks } from '../src/core/document'
import { exportPdf, printablePdf } from '../src/core/export'
import { loadProject, saveProject } from '../src/core/project'
import { arrow, normalizeInk } from '../src/core/ink'

const wasm = await readFile('node_modules/@embedpdf/pdfium/dist/pdfium.wasm')
const api = await initialize(
  wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength) as ArrayBuffer,
)
const resources = {
  font: () => readFile('assets/NotoSansSC-Regular.ttf'),
  remove: async (...args: Parameters<typeof api.remove>) => api.remove(...args),
}
async function source() {
  const doc = await PDFDocument.create()
  const page = doc.addPage([610, 850])
  page.setCropBox(10, 20, 595, 820)
  page.drawRectangle({ x: 30, y: 620, width: 330, height: 40, color: rgb(0.85, 0.93, 0.89) })
  page.drawText('Replace this line', { x: 45, y: 638, size: 16 })
  page.drawText('Keep this line', { x: 45, y: 590, size: 16 })
  return inspectPdf({ name: '原件.pdf', data: await doc.save() })
}
const text = (value: string, turn: Turn = 0): Mark => ({
  id: uid(),
  kind: 'text',
  text: value,
  size: 16,
  turn,
  color: '#127660',
  weight: 2,
  x: 35,
  y: 186,
  width: 180,
  height: 22,
})

test('replacement is searchable and does not leave the old text in page objects', async () => {
  const book = await source()
  const p = book.pages[0]
  const run = api.inspect(book.sources[0].data, p)[0]
  p.removed = [run.index]
  p.marks = [{ ...text('已签收 368.00'), replaces: run.index, bold: true }]
  const bytes = await exportPdf(book, resources)
  const result = api.inspect(bytes, p)
  assert.deepEqual(
    result.map((r) => r.text),
    ['Keep this line', '已签收 368.00'],
  )
  assert.equal(result[1].y, 186)
  assert.equal(result[1].x, 35)
  assert.equal(result[1].color, '#127660')
  assert.equal(api.inspect(book.sources[0].data, p)[0].text, 'Replace this line')
})
test('replace all pieces of a split customer name after saving and reopening a rotated project', async () => {
  const pdf = await PDFDocument.create()
  pdf.registerFontkit(fontkit)
  const font = await pdf.embedFont(await resources.font(), { subset: true })
  const page = pdf.addPage([595, 842])
  page.setRotation(degrees(90))
  for (const [x, label] of [
    [45, '客户名称'],
    [181, '松岚'],
    [213, '工'],
    [229, '作室'],
    [355, '保留字段'],
  ] as const) {
    page.drawText(label, { x, y: 667, size: 16, font })
  }
  const book = await inspectPdf({ name: '拆分文字.pdf', data: await pdf.save() })
  const p = book.pages[0]
  const raw = api.inspect(book.sources[0].data, p)
  const runs = editableRuns(raw, [], true)
  assert.deepEqual(
    runs.map((r) => r.text),
    ['客户名称', '松岚工作室', '保留字段'],
  )
  const group = runs[1]
  assert.deepEqual(group.indexes, [1, 2, 3])
  p.removed = group.indexes
  p.marks = [{ ...text('沐光工作室'), x: group.x, y: group.y, replaces: group.index }]
  const restored = await loadProject(saveProject(book))
  assert.deepEqual(restored.pages[0].removed, [1, 2, 3])
  const bytes = await exportPdf(restored, resources)
  assert.equal((await PDFDocument.load(bytes)).getPage(0).getRotation().angle, 90)
  const result = api.inspect(bytes, p)
  assert.deepEqual(
    result.map((r) => r.text.trimEnd()),
    ['客户名称', '保留字段', '沐光工作室'],
  )
  assert.equal(result[2].x, group.x)
  assert.equal(result[2].y, group.y)
  assert.deepEqual(api.inspect(book.sources[0].data, p), raw)
})

test('rotated crop origins survive all four page rotations', async () => {
  const book = await source(),
    p = book.pages[0]
  for (const angle of [0, 90, 180, 270] as const) {
    p.turn = angle
    p.marks = [text('定位测试', angle)]
    const bytes = await exportPdf(book, resources)
    const run = api.inspect(bytes, p).at(-1)!
    assert.equal(run.text, '定位测试')
    assert.equal(run.turn, angle)
    assert.ok(Math.abs(run.y - 186) < 0.001)
    assert.ok(Math.abs(run.x - 35) < 0.001)
    assert.equal((await PDFDocument.load(bytes)).getPage(0).getRotation().angle, angle)
    const point = changeFrame({ x: 21, y: 35 }, p, 0, angle)
    assert.deepEqual(changeFrame(point, p, angle, 0), { x: 21, y: 35 })
  }
})
test('reordering, duplicate changes, blank and merged pages stay independent', async () => {
  const book = joinBooks([await source(), await source()])
  const a = book.pages[0],
    b = clonePage(a)
  b.removed = [api.inspect(book.sources[0].data, a)[0].index]
  b.marks = [text('仅副本有此文本')]
  b.turn = 90
  book.pages = [book.pages[1], b, blankBook().pages[0], a]
  const bytes = await exportPdf(book, resources)
  const doc = await PDFDocument.load(bytes)
  assert.equal(doc.getPageCount(), 4)
  assert.equal(doc.getPage(1).getRotation().angle, 90)
  assert.equal(doc.getPage(3).getRotation().angle, 0)
  for (const [index, pg] of book.pages.entries()) {
    const results = api.inspect(bytes, { ...pg, index }).map((r) => r.text)
    assert.equal(results.includes('仅副本有此文本'), index === 1)
    assert.equal(results.includes('Replace this line'), index === 3 || index === 0)
  }
})
test('project restores sources and vector objects, rejects malformed input', async () => {
  const book = await source()
  const p = book.pages[0]
  p.marks = [
    text('工程草稿'),
    {
      id: uid(),
      kind: 'arrow',
      turn: 0,
      color: '#ff2010',
      weight: 3,
      ...normalizeInk(arrow({ x: 160, y: 195 }, { x: 240, y: 210 }, 3)),
    },
  ]
  const restored = await loadProject(saveProject(book))
  assert.equal(restored.name, book.name)
  assert.deepEqual(restored.sources[0].data, book.sources[0].data)
  assert.deepEqual(restored.pages[0].marks[1].strokes, p.marks[1].strokes)
  assert.equal(restored.pages[0].source, restored.sources[0].id)
  assert.ok((await exportPdf(restored, resources)).length > 1000)
  p.marks[0].color = 'url(https://example.invalid)'
  await assert.rejects(() => loadProject(saveProject(book)), /工程/)
  await assert.rejects(() => inspectPdf({ name: '坏文件.pdf', data: new Uint8Array([0, 1]) }), /文件头/)
})
test('range parser rejects missing, reversed or out-of-range pages', () => {
  assert.deepEqual(parseRange('2， 1, 3-5,3', 5), [1, 0, 2, 3, 4])
  for (const s of ['', '3-1', '0', '7', '1,', '3.2', '1-999999999']) assert.throws(() => parseRange(s, 6))
})
test('AcroForm fields remain interactive and structure-changing operations are blocked', async () => {
  const pdf = await PDFDocument.create()
  const p = pdf.addPage()
  const field = pdf.getForm().createTextField('reference')
  field.setText('reference-293')
  field.addToPage(p, { x: 30, y: 60, width: 150, height: 22 })
  const book = await inspectPdf({ name: '表单.pdf', data: await pdf.save() })
  assert.equal(book.sources[0].form, true)
  book.pages[0].marks = [text('保留表单')]
  const result = await PDFDocument.load(await exportPdf(book, resources))
  assert.equal(result.getForm().getTextField('reference').getText(), 'reference-293')
  book.pages.push(clonePage(book.pages[0]))
  await assert.rejects(() => exportPdf(book, resources), /表单/)
})
test('print snapshot includes unsaved changes without modifying the project or its source', async () => {
  const book = await source()
  const page = book.pages[0]
  const run = api.inspect(book.sources[0].data, page)[0]
  page.removed = [run.index]
  page.marks = [{ ...text('打印当前修改'), replaces: run.index }]
  const before = saveProject(book)
  const data = await printablePdf(book, resources)
  assert.deepEqual(
    api.inspect(data, page).map((r) => r.text),
    ['Keep this line', '打印当前修改'],
  )
  assert.deepEqual(saveProject(book), before)
})
test('signed prints use the original PDF and never substitute it for a changed project', async () => {
  const pdf = await PDFDocument.create()
  pdf.addPage().setRotation(degrees(90))
  pdf.catalog.set(PDFName.of('Perms'), pdf.context.obj({}))
  const input = await pdf.save()
  const book = await inspectPdf({ name: '只读.pdf', data: input })
  assert.equal(book.sources[0].signed, true)
  assert.deepEqual(await printablePdf(book, resources), input)
  await assert.rejects(() => exportPdf(book, resources), /签名/)
  book.pages[0].turn = 0
  await assert.rejects(() => printablePdf(book, resources), /未修改/)
  book.pages[0].turn = 90
  book.pages[0].marks = [text('不能静默丢失')]
  await assert.rejects(() => printablePdf(book, resources), /未修改/)
  book.pages[0].marks = []
  book.pages.push(clonePage(book.pages[0]))
  await assert.rejects(() => printablePdf(book, resources), /未修改/)
})
test('refuse missing glyphs and documents with a signature flag', async () => {
  const book = blankBook()
  book.pages[0].marks = [text('🧑')]
  await assert.rejects(() => exportPdf(book, resources), /字库/)
  const signed = await source()
  signed.sources[0].signed = true
  await assert.rejects(() => exportPdf(signed, resources), /签名/)
})
