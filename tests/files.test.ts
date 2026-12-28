import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, writeFile, readFile, rm, link, readdir } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { Files, atomicWrite, safeName, validateOutput } from '../desktop/files'
import { blankBook, clonePage, movePage, updatePage } from '../src/core/model'
import { begin, transact } from '../src/core/history'
import { loadProject, saveProject } from '../src/core/project'
import { PDFDocument } from 'pdf-lib'
import { inspectPdf } from '../src/core/document'
import { windowsDocuments } from '../desktop/windows'

test('Explorer arguments include only explicit local PDF or project paths', () => {
  const pdf = String.raw`C:\项目 和合同\一页.PDF`
  const project = String.raw`D:\Documents\工作.inkpage`
  assert.deepEqual(
    windowsDocuments([
      '--user-data-dir=C:\\profile.pdf',
      'https://example.com/document.pdf',
      'data:text/plain,.pdf',
      String.raw`\\host\share\unknown.pdf`,
      String.raw`C:\main.txt:extra.pdf`,
      'foo.inkpage',
      'file.PDF.exe',
      pdf,
      project,
      pdf,
    ]),
    [pdf, project],
  )
  assert.equal(safeName('CON.pdf', 'project'), '_CON.inkpage')
  assert.equal(safeName('Lpt1.test', 'pdf'), '_Lpt1.test.pdf')
})

test('save guards source identity including hard links, extension, and partial output', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'inkpage-files-'))
  t.after(() => rm(dir, { recursive: true, force: true }))
  const original = join(dir, '签字前的合同.pdf'),
    alias = join(dir, '另一处文件.pdf')
  const copy = join(dir, '新合同.pdf')
  const files = new Files()
  const data = Buffer.from('%PDF-1.7\n%test input')
  await writeFile(original, data)
  await link(original, alias)
  assert.equal((await files.read([original]))[0].name, '签字前的合同.pdf')
  const other = Buffer.from('%PDF-1.7\n%changed')
  await assert.rejects(() => files.write(original, 'pdf', other), /原件/)
  await assert.rejects(() => files.write(alias, 'pdf', other), /原件/)
  assert.deepEqual(await readFile(original), data)
  await assert.rejects(() => files.write(copy + '.exe', 'pdf', other), /扩展名/)
  await assert.rejects(() => files.write(copy, 'pdf', Buffer.from('empty')), /格式/)
  await files.write(copy, 'pdf', other)
  assert.deepEqual(await readFile(copy), other)
  await assert.rejects(() => atomicWrite(dir, new Uint8Array([1])))
  assert.equal((await readdir(dir)).filter((name) => name.endsWith('.tmp')).length, 0)
  assert.throws(() => validateOutput('project', data))
  assert.equal(safeName('../../测试文档.pdf', 'project'), '测试文档.inkpage')
})
test('invalid source and mismatched project data cannot silently change the page count', async () => {
  const b = blankBook()
  const payload = JSON.parse(new TextDecoder().decode(saveProject(b)))
  payload.pages[0].src = 5
  await assert.rejects(() => loadProject(new TextEncoder().encode(JSON.stringify(payload))))
  payload.pages[0].src = -1
  payload.pages[0].turn = 13
  await assert.rejects(() => loadProject(new TextEncoder().encode(JSON.stringify(payload))))
  await assert.rejects(() => inspectPdf({ name: 'zero.pdf', data: new Uint8Array(0) }))
})
test('history transactions drop redo after a different edit and preserve source bytes by reference', async () => {
  const pdf = await PDFDocument.create()
  pdf.addPage()
  const book = await inspectPdf({ name: '历史.pdf', data: await pdf.save() })
  const id = book.pages[0].id
  const a = { ...book, pages: [...book.pages, clonePage(book.pages[0])] }
  const changed = transact(begin(book), { type: 'change', state: { book: a, page: a.pages[1].id } })
  const undone = transact(changed, { type: 'undo' })
  assert.equal(undone.now.book, book)
  assert.equal(transact(undone, { type: 'redo' }).now.book, a)
  assert.equal(a.sources[0].data, book.sources[0].data)
  const alternative = transact(undone, {
    type: 'change',
    state: { book: updatePage(book, id, { turn: 90 }), page: id },
  })
  assert.equal(alternative.future.length, 0)
  assert.equal(movePage(a, 1, 0).pages[1].id, id)
  let h = alternative
  for (let n = 0; n < 88; n++) h = transact(h, { type: 'change', state: { book: { ...book }, page: id } })
  assert.equal(h.past.length, 80)
})
