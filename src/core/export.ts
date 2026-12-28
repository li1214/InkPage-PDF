// Adapted from the ordered object embedding in ShizukuIchi/pdf-editor,
// src/utils/PDF.js. Copyright (c) 2020 ShizukuIchi. MIT, see licenses/.
// Extends the original writer with native CJK text, page edits, rotation,
// non-zero crop offsets, failure propagation, and true source text removal.
import {
  PDFDocument,
  PDFPage,
  PDFFont,
  PDFImage,
  LineCapStyle,
  LineJoinStyle,
  BlendMode,
  TextRenderingMode,
  concatTransformationMatrix,
  degrees,
  popGraphicsState,
  pushGraphicsState,
  rgb,
  setLineCap,
  setLineJoin,
  setLineWidth,
  setStrokingColor,
  setTextRenderingMode,
} from 'pdf-lib'
import fontkit from '@pdf-lib/fontkit'
import { type Book, type Page, type Mark, pdfFrame, pristineOrder, sizeAt } from './model'
import type { Removal } from './pdfium'
import { pathD } from './ink'
import { inspectPdf } from './document'

type Resources = {
  font: () => Promise<Uint8Array>
  remove: (data: Uint8Array, changes: Removal[]) => Promise<Uint8Array>
}
const load = (bytes: Uint8Array) => PDFDocument.load(bytes, { updateMetadata: false })
export function pdfColor(hex: string) {
  const n = parseInt(hex.slice(1), 16)
  return rgb((n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255)
}
async function assemble(book: Book, resources: Resources) {
  if (!book.pages.length) throw new Error('请至少保留一页。')
  if (book.sources.some((s) => s.signed)) throw new Error('数字签名文档仅支持阅读，修改会使签名失效。')
  const rebuild = async (bytes: Uint8Array, pages: Page[]) => {
    const edits = pages.filter((p) => p.removed.length).map(({ index, removed }) => ({ index, removed }))
    return load(edits.length ? await resources.remove(bytes, edits) : bytes)
  }
  // Keep the catalog, outlines, annotations and AcroForm tree in the common case.
  if (pristineOrder(book)) return rebuild(book.sources[0].data, book.pages)
  if (book.sources.some((s) => s.form)) throw new Error('交互式表单不支持调整页面或仅导出部分页面。')
  const doc = await PDFDocument.create()
  const copied = new Map<string, PDFPage>()
  for (const src of book.sources) {
    // Do not ask copyPages to clone the same underlying page twice in one
    // operation. Its reference memoization would share resources and edits.
    const batches: Map<number, Page>[] = []
    for (const pg of book.pages.filter((p) => p.source === src.id)) {
      let bucket = batches.find((b) => !b.has(pg.index))
      if (!bucket) {
        bucket = new Map()
        batches.push(bucket)
      }
      bucket.set(pg.index, pg)
    }
    let original: PDFDocument | undefined
    for (const batch of batches) {
      const list = [...batch.values()]
      const source = list.some((p) => p.removed.length)
        ? await rebuild(src.data, list)
        : (original ??= await load(src.data))
      const pages = await doc.copyPages(source, [...batch.keys()])
      list.forEach((p, i) => copied.set(p.id, pages[i]))
    }
  }
  for (const desc of book.pages) {
    if (!desc.source) doc.addPage([desc.width, desc.height])
    else {
      const copy = copied.get(desc.id)
      if (!copy) throw new Error('页面缺少原始 PDF。')
      doc.addPage(copy)
    }
  }
  return doc
}
export async function printablePdf(book: Book, resources: Resources): Promise<Uint8Array> {
  if (!book.sources.some((s) => s.signed)) return exportPdf(book, resources)

  // Keep signed originals byte-for-byte intact. A modified project must never
  // silently print a different set of pages or omit the user's annotations.
  const invalid = '签名文档只支持打印未修改的原件。请打开原始 PDF。'
  if (!pristineOrder(book) || book.pages.some((p) => p.removed.length || p.marks.length))
    throw new Error(invalid)
  const source = book.sources[0]
  const original = await inspectPdf(source)
  if (book.pages.some((p, i) => p.turn !== original.pages[i].turn)) throw new Error(invalid)
  return source.data
}
export async function exportPdf(book: Book, resources: Resources): Promise<Uint8Array> {
  const doc = await assemble(book, resources)
  doc.registerFontkit(fontkit)
  const images = new Map<string, PDFImage>()
  let font: PDFFont | undefined
  let supported: Set<number> | undefined
  async function prepare(page: PDFPage, desc: Page, object: Mark) {
    const { height: pageHeight } = sizeAt(desc, object.turn)
    const { x, y, width, height, weight } = object
    const color = pdfColor(object.color)
    const bottom = pageHeight - y - height
    if (object.kind === 'image') {
      const data = object.image!
      let image = images.get(data)
      if (!image) {
        image = data.startsWith('data:image/jpeg;') ? await doc.embedJpg(data) : await doc.embedPng(data)
        images.set(data, image)
      }
      return () => page.drawImage(image!, { x, y: bottom, width, height })
    }
    if (object.kind === 'text') {
      if (!font) {
        font = await doc.embedFont(await resources.font(), {
          subset: true,
          features: { liga: false, kern: false },
        })
        supported = new Set(font.getCharacterSet())
      }
      const text = object.text!
      const size = object.size!
      const absent = Array.from(text).find((c) => c !== '\n' && !supported!.has(c.codePointAt(0)!))
      if (absent) throw new Error('字库中没有“' + absent + '”，请更换字符后再导出。')
      return () => {
        if (object.bold)
          page.pushOperators(
            setStrokingColor(color),
            setLineWidth(size * 0.032),
            setTextRenderingMode(TextRenderingMode.FillAndOutline),
          )
        page.drawText(text, { x, y: pageHeight - y - size, size, font, color, lineHeight: 1.35 * size })
      }
    }
    if (object.kind === 'highlight')
      return () =>
        page.drawRectangle({
          x,
          y: bottom,
          width,
          height,
          color,
          opacity: 0.48,
          blendMode: BlendMode.Multiply,
        })
    if (object.kind === 'rectangle')
      return () =>
        page.drawRectangle({ x, y: bottom, width, height, borderColor: color, borderWidth: weight })
    return () => {
      page.pushOperators(setLineCap(LineCapStyle.Round), setLineJoin(LineJoinStyle.Round))
      page.drawSvgPath(pathD(object.strokes!), {
        x,
        y: pageHeight - y,
        borderColor: color,
        borderWidth: weight,
        borderLineCap: LineCapStyle.Round,
      })
    }
  }
  const pages = doc.getPages()
  for (const [i, desc] of book.pages.entries()) {
    const page = pages[i]
    page.setRotation(degrees(desc.turn))
    // Deliberately keep layer ordering independent of font and image I/O.
    for (const object of desc.marks) {
      const draw = await prepare(page, desc, object)
      page.pushOperators(pushGraphicsState(), concatTransformationMatrix(...pdfFrame(desc, object.turn)))
      draw()
      page.pushOperators(popGraphicsState())
    }
  }
  const bytes = await doc.save({ updateFieldAppearances: false, addDefaultPage: false })
  const reopened = await load(bytes)
  if (reopened.getPageCount() !== book.pages.length) throw new Error('文件页数校验失败，未写入磁盘。')
  return bytes
}
