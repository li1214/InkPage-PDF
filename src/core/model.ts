// Geometric measurements are in unscaled PDF user units, relative to the CropBox.
export type Point = { x: number; y: number }
export type Size = { width: number; height: number }
export type Box = Point & Size
export type Turn = 0 | 90 | 180 | 270
export type Stroke = Point[]
export type InkKind = 'pen' | 'signature' | 'arrow'
export type MarkKind = 'text' | 'image' | 'highlight' | 'rectangle' | InkKind
export type Tool = 'select' | 'edit' | MarkKind
export type Mark = Box & {
  id: string
  kind: MarkKind
  // The orientation in which this object was inserted. Page rotation never
  // rewrites its coordinates and four 90-degree turns are lossless.
  turn: Turn
  color: string
  weight: number
  text?: string
  size?: number
  bold?: boolean
  image?: string
  strokes?: Stroke[]
  replaces?: number
}
export type Source = {
  id: string
  name: string
  data: Uint8Array
  count: number
  form: boolean
  signed: boolean
}
export type Page = Size & {
  id: string
  source: string | null
  index: number
  turn: Turn
  left: number
  bottom: number
  marks: Mark[]
  // Original page object indexes, distinct from inserted mark ids.
  removed: number[]
}
export type Book = { name: string; sources: Source[]; pages: Page[] }
export type TextRun = Box & {
  index: number
  text: string
  size: number
  turn: Turn
  color: string
  bold: boolean
}
export const uid = () => crypto.randomUUID() as string
export const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value))
export const orientation = (value: number) => (((value % 360) + 360) % 360) as Turn
export const sizeAt = ({ width, height }: Size, turn: Turn): Size =>
  turn % 180 ? { width: height, height: width } : { width, height }
export const viewSize = (page: Page) => sizeAt(page, page.turn)
export function rotatePoint({ x, y }: Point, { width: w, height: h }: Size, degree: Turn) {
  switch (degree) {
    case 90:
      return { x: h - y, y: x }
    case 180:
      return { x: w - x, y: h - y }
    case 270:
      return { x: y, y: w - x }
    default:
      return { x, y }
  }
}
export function changeFrame(point: Point, page: Size, from: Turn, to: Turn) {
  return rotatePoint(point, sizeAt(page, from), orientation(to - from))
}
export function svgFrame(page: Page, from: Turn) {
  const { width: w, height: h } = sizeAt(page, from)
  switch (orientation(page.turn - from)) {
    case 90:
      return 'matrix(0 1 -1 0 ' + h + ' 0)'
    case 180:
      return 'matrix(-1 0 0 -1 ' + w + ' ' + h + ')'
    case 270:
      return 'matrix(0 -1 1 0 0 ' + w + ')'
    default:
      return undefined
  }
}
// PDF drawing operators have a bottom-left origin and positive Y goes up.
export function pdfFrame(
  { left: x, bottom: y, width: w, height: h }: Page,
  turn: Turn,
): [number, number, number, number, number, number] {
  switch (turn) {
    case 90:
      return [0, 1, -1, 0, x + w, y]
    case 180:
      return [-1, 0, 0, -1, x + w, y + h]
    case 270:
      return [0, -1, 1, 0, x, y + h]
    default:
      return [1, 0, 0, 1, x, y]
  }
}
export const blankPage = (): Page => ({
  id: uid(),
  source: null,
  index: 0,
  width: 595.28,
  height: 841.89,
  left: 0,
  bottom: 0,
  turn: 0,
  marks: [],
  removed: [],
})
export const blankBook = (): Book => ({ name: '未命名文档.pdf', pages: [blankPage()], sources: [] })
export function clonePage(page: Page): Page {
  return { ...page, id: uid(), marks: page.marks.map((m) => ({ ...m, id: uid() })) }
}
export function updatePage(book: Book, id: string, next: Partial<Page>): Book {
  return { ...book, pages: book.pages.map((p) => (p.id === id ? { ...p, ...next } : p)) }
}
export function movePage(book: Book, from: number, to: number): Book {
  if (from === to || from < 0 || to < 0 || Math.max(from, to) >= book.pages.length) return book
  const pages = [...book.pages]
  pages.splice(to, 0, pages.splice(from, 1)[0])
  return { ...book, pages }
}
export function pristineOrder({ sources, pages }: Book) {
  return (
    sources.length === 1 &&
    pages.length === sources[0].count &&
    pages.every((p, i) => p.source === sources[0].id && p.index === i)
  )
}
export function parseRange(input: string, count: number): number[] {
  const result = new Set<number>()
  for (const piece of input.replaceAll('，', ',').split(',')) {
    const m = /^\s*(\d+)\s*(?:[-–—]\s*(\d+)\s*)?$/.exec(piece)
    if (!m) throw new Error('请按 1, 3-5 这样的格式填写页码。')
    const first = Number(m[1]),
      last = Number(m[2] ?? m[1])
    if (first < 1 || last > count || first > last)
      throw new Error('页码需要在 1 到 ' + count + ' 之间，范围从小到大填写。')
    for (let n = first; n <= last; n++) result.add(n - 1)
  }
  return [...result]
}
export function constrain(m: Mark, page: Size): Mark {
  const { width, height } = sizeAt(page, m.turn)
  return {
    ...m,
    x: clamp(m.x, 0, Math.max(0, width - m.width)),
    y: clamp(m.y, 0, Math.max(0, height - m.height)),
  }
}
export function resize(m: Mark, factor: number): Mark {
  const ratio = m.kind === 'text' ? clamp(factor, 5 / m.size!, 180 / m.size!) : clamp(factor, 0.02, 50)
  return {
    ...m,
    width: m.width * ratio,
    height: m.height * ratio,
    size: m.size ? m.size * ratio : undefined,
    strokes: m.strokes?.map((stroke) => stroke.map((p) => ({ x: p.x * ratio, y: p.y * ratio }))),
  }
}
export const tools: Record<Tool, string> = {
  select: '选择',
  edit: '编辑原文',
  text: '添加文字',
  image: '图片',
  signature: '签名',
  highlight: '高亮',
  pen: '画笔',
  rectangle: '矩形',
  arrow: '箭头',
}
export const palette = ['#1b2838', '#147C74', '#205ECF', '#7561BC', '#D23B48', '#DC7720']
export const highlighters = ['#FFDB36', '#7BE697', '#59DCE1', '#7CABFF', '#BB95F1', '#FF93AB']
export const titleFor = (m: Mark) => (m.kind === 'text' ? m.text!.replaceAll('\n', ' ') : tools[m.kind])
