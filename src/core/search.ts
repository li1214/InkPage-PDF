import { orientation, rotatePoint, type Box, type Page, type Turn } from './model'

export type Hit = Box & { page: string; turn: Turn }
type Piece = {
  str: string
  width: number
  height: number
  transform: number[]
  hasEOL: boolean
}
type Span = {
  start: number
  end: number
  x: number
  baseline: number
  width: number
  size: number
  turn: Turn
}

// A CoreText font fallback can encode 工 as the visually identical Kangxi
// radical ⼯. Fold compatibility glyphs only for matching, never for display or
// export. The simplified page radical has no Unicode compatibility mapping.
export const searchKey = (text: string) => text.normalize('NFKC').replaceAll('⻚', '页').toLowerCase()

// PDF.js may emit several adjacent chunks for one word (a font change, a
// ligature, or a new content operator). Match across chunks on the same line.
// Keep per-chunk geometry so highlights don't drift across mixed-width text.
export function findText(page: Page, items: Piece[], term: string): Hit[] {
  const query = searchKey(term.trim())
  const hits: Hit[] = []
  if (!query) return hits
  let line = ''
  const spans: Span[] = []
  function flush() {
    let offset = 0,
      part = 0
    while (offset < line.length && hits.length < 2000) {
      const start = line.indexOf(query, offset)
      if (start < 0) break
      const end = start + query.length
      while (spans[part].end <= start) part++
      const first = spans[part]
      const x = first.x + (first.width * (start - first.start)) / (first.end - first.start)
      let y = first.baseline - first.size * 0.92,
        bottom = first.baseline + first.size * 0.26
      while (spans[part].end < end) {
        const next = spans[++part]
        y = Math.min(y, next.baseline - next.size * 0.92)
        bottom = Math.max(bottom, next.baseline + next.size * 0.26)
      }
      const last = spans[part]
      const right = last.x + (last.width * (end - last.start)) / (last.end - last.start)
      hits.push({
        page: page.id,
        turn: first.turn,
        x,
        y,
        width: Math.max(first.size * 0.35, right - x),
        height: bottom - y,
      })
      offset = end
    }
    line = ''
    spans.length = 0
  }
  for (const item of items) {
    if (hits.length >= 2000) break
    const value = searchKey(item.str)
    if (value) {
      const [a, b, c, d, tx, ty] = item.transform
      const turn = orientation(Math.round(Math.atan2(b, a) / (Math.PI / 2)) * 90)
      const anchor = rotatePoint({ x: tx - page.left, y: page.bottom + page.height - ty }, page, turn)
      const size = Math.hypot(c, d) || item.height
      const prev = spans.at(-1)
      if (prev) {
        const gap = anchor.x - prev.x - prev.width
        const em = Math.max(size, prev.size)
        if (
          prev.turn !== turn ||
          Math.abs(anchor.y - prev.baseline) > em * 0.12 ||
          gap < -em * 0.25 ||
          gap > em * 0.55 ||
          (!value.trim() && item.width > em)
        )
          flush()
      }
      spans.push({
        start: line.length,
        end: line.length + value.length,
        x: anchor.x,
        baseline: anchor.y,
        width: item.width,
        size,
        turn,
      })
      line += value
    }
    if (item.hasEOL) flush()
  }
  flush()
  return hits
}
