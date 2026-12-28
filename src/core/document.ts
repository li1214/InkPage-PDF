import { PDFArray, PDFDict, PDFDocument, PDFName } from 'pdf-lib'
import { orientation, uid, type Book, type Page, type Source } from './model'

export const maxDocumentBytes = 128 * 1024 * 1024
export const maxProjectBytes = 256 * 1024 * 1024
export const maxPages = 2000
export type FileData = { name: string; data: Uint8Array }
export async function inspectPdf(file: FileData): Promise<Book> {
  if (!file.data.length || file.data.length > maxDocumentBytes)
    throw new Error('请打开非空且不超过 128 MB 的 PDF 文件。')
  const header = new TextDecoder().decode(file.data.subarray(0, 1024))
  if (!header.includes('%PDF-')) throw new Error('没有找到 PDF 文件头，请检查文件格式。')
  let doc: PDFDocument
  try {
    doc = await PDFDocument.load(file.data, { updateMetadata: false })
  } catch (e) {
    if (/encrypted|password/i.test(String(e)))
      throw new Error('此 PDF 受密码保护。请先用有权限的阅读器另存未加密副本。')
    throw new Error('无法读取 PDF，文件可能损坏或尚未下载完整。')
  }
  const source: Source = { ...file, id: uid(), count: doc.getPageCount(), form: false, signed: false }
  if (!source.count || source.count > maxPages) throw new Error('当前支持 1 至 ' + maxPages + ' 页的文档。')
  const name = PDFName.of
  const form = doc.catalog.lookupMaybe(name('AcroForm'), PDFDict)
  source.form = !!form && (!!form.lookupMaybe(name('Fields'), PDFArray)?.size() || form.has(name('XFA')))
  source.signed =
    doc.catalog.has(name('Perms')) ||
    doc.context
      .enumerateIndirectObjects()
      .some(([, obj]) => obj instanceof PDFDict && obj.has(name('ByteRange')) && obj.has(name('Contents')))
  const pages: Page[] = doc.getPages().map((pg, index) => {
    const media = pg.getMediaBox(),
      crop = pg.getCropBox()
    const left = Math.max(media.x, crop.x),
      bottom = Math.max(media.y, crop.y)
    const width = Math.min(media.x + media.width, crop.x + crop.width) - left
    const height = Math.min(media.y + media.height, crop.y + crop.height) - bottom
    const r = pg.getRotation().angle
    if (
      !Number.isFinite(width + height + left + bottom + r) ||
      width < 1 ||
      height < 1 ||
      Math.max(width, height) > 50000 ||
      r % 90
    )
      throw new Error('第 ' + (index + 1) + ' 页的尺寸或旋转角度无效。')
    return {
      left,
      bottom,
      width,
      height,
      index,
      id: uid(),
      source: source.id,
      turn: orientation(r),
      marks: [],
      removed: [],
    }
  })
  return { name: source.name, pages, sources: [source] }
}
export function guardBook(book: Book) {
  if (
    book.pages.length > maxPages ||
    book.sources.reduce((n, s) => n + s.data.byteLength, 0) > maxDocumentBytes
  )
    throw new Error('合并后的文档超过 128 MB 或 ' + maxPages + ' 页。请分批处理。')
}
export function joinBooks(books: Book[]): Book {
  if (!books.length) throw new Error('未选择文件。')
  if (books.length > 1 && books.some((b) => b.sources.some((s) => s.form || s.signed)))
    throw new Error('含交互表单或数字签名的 PDF 请单独打开，避免合并破坏文档结构。')
  const joined = {
    name: books[0].name,
    pages: books.flatMap((b) => b.pages),
    sources: books.flatMap((b) => b.sources),
  }
  guardBook(joined)
  return joined
}
