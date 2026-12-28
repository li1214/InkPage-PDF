import { blankPage, uid, type Book, type Mark, type Page, type Turn, type Stroke } from './model'
import { guardBook, inspectPdf, maxPages, maxProjectBytes } from './document'

// A project is an explicit local working copy, including the source documents.
// Ordinary PDF exports never contain this archive or our undo history.
const format = 'inkpage-project'
function encode(data: Uint8Array): string {
  const chunks: string[] = []
  for (let off = 0; off < data.length; off += 24576)
    chunks.push(btoa(String.fromCharCode(...data.subarray(off, off + 24576))))
  return chunks.join('')
}
function decode(value: string): Uint8Array {
  const bytes = atob(value)
  const data = new Uint8Array(bytes.length)
  for (let i = 0; i < data.length; i++) data[i] = bytes.charCodeAt(i)
  return data
}
export function saveProject(book: Book) {
  const sources = book.sources.map((s) => ({ name: s.name, base64: encode(s.data) }))
  const pages = book.pages.map((p) => ({
    src: p.source === null ? -1 : book.sources.findIndex((s) => s.id === p.source),
    index: p.index,
    turn: p.turn,
    removed: p.removed,
    marks: p.marks,
  }))
  const data = new TextEncoder().encode(
    JSON.stringify({ format, version: 1, name: book.name, sources, pages }),
  )
  if (data.byteLength > maxProjectBytes) throw new Error('工程超过 256 MB，请减少图片或拆分文档后再保存。')
  return data
}
function check(cond: unknown): asserts cond {
  if (!cond) throw new Error('工程文件不完整或版本不兼容，请检查原文件。')
}
function finite(n: unknown, min = -50000, max = 50000): n is number {
  return typeof n === 'number' && Number.isFinite(n) && n >= min && n <= max
}
function readTurn(v: unknown): Turn {
  check(v === 0 || v === 90 || v === 180 || v === 270)
  return v
}
function readMark(m: Mark): Mark {
  check(m && ['text', 'image', 'pen', 'signature', 'arrow', 'rectangle', 'highlight'].includes(m.kind))
  check(
    finite(m.x) &&
      finite(m.y) &&
      finite(m.width, 0.001, 100000) &&
      finite(m.height, 0.001, 100000) &&
      finite(m.weight, 0.01, 100),
  )
  check(typeof m.color === 'string' && /^#[0-9a-f]{6}$/i.test(m.color))
  const mark: Mark = {
    id: uid(),
    kind: m.kind,
    x: m.x,
    y: m.y,
    width: m.width,
    height: m.height,
    turn: readTurn(m.turn),
    weight: m.weight,
    color: m.color,
  }
  switch (m.kind) {
    case 'text':
      check(
        typeof m.text === 'string' && m.text.length > 0 && m.text.length <= 32000 && finite(m.size, 1, 300),
      )
      mark.text = m.text
      mark.size = m.size
      mark.bold = !!m.bold
      if (m.replaces !== undefined) {
        check(Number.isSafeInteger(m.replaces) && m.replaces >= 0)
        mark.replaces = m.replaces
      }
      break
    case 'image':
      check(
        typeof m.image === 'string' &&
          m.image.length < 48 * 1024 * 1024 &&
          /^data:image\/(png|jpeg);base64,[a-zA-Z0-9+/]+=*$/.test(m.image),
      )
      mark.image = m.image
      break
    case 'pen':
    case 'signature':
    case 'arrow':
      check(Array.isArray(m.strokes) && m.strokes.length > 0)
      mark.strokes = m.strokes.map((line: Stroke) => {
        check(Array.isArray(line) && line.length && line.length <= 100000)
        return line.map((pt) => {
          check(pt && finite(pt.x) && finite(pt.y))
          return { x: pt.x, y: pt.y }
        })
      })
  }
  return mark
}
export async function loadProject(data: Uint8Array): Promise<Book> {
  check(data.length <= maxProjectBytes)
  const file = JSON.parse(new TextDecoder().decode(data))
  check(
    file?.format === format && file.version === 1 && typeof file.name === 'string' && file.name.length <= 512,
  )
  check(Array.isArray(file.sources) && file.sources.length <= maxPages)
  check(Array.isArray(file.pages) && file.pages.length && file.pages.length <= maxPages)
  const docs: Book[] = []
  for (const src of file.sources) {
    check(src && typeof src.name === 'string' && src.name.length <= 512 && typeof src.base64 === 'string')
    docs.push(await inspectPdf({ name: src.name, data: decode(src.base64) }))
  }
  const pages: Page[] = []
  for (const p of file.pages) {
    check(
      p && Number.isSafeInteger(p.src) && p.src >= -1 && p.src < docs.length && Number.isSafeInteger(p.index),
    )
    const original = p.src < 0 ? blankPage() : docs[p.src].pages[p.index]
    check(original && Array.isArray(p.marks) && p.marks.length <= 20000)
    check(
      Array.isArray(p.removed) &&
        p.removed.every((n: number) => Number.isSafeInteger(n) && n >= 0 && n < 10000000),
    )
    check(p.src >= 0 || !p.removed.length)
    pages.push({
      ...original,
      id: uid(),
      turn: readTurn(p.turn),
      marks: p.marks.map(readMark),
      removed: [...new Set<number>(p.removed)],
    })
  }
  const book = { name: file.name, sources: docs.flatMap((b) => b.sources), pages }
  guardBook(book)
  return book
}
