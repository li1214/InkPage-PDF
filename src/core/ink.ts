// Adapted from ShizukuIchi/pdf-editor, src/DrawingCanvas.svelte (MIT).
// Copyright (c) 2020 ShizukuIchi. See licenses/ShizukuIchi-pdf-editor.txt.
// Keep pressure-independent vector paths; all strokes share a local origin.
import type { Stroke, Point } from './model'
export function normalizeInk(paths: Stroke[], pad = 2) {
  let minX = Infinity,
    minY = Infinity,
    maxX = -Infinity,
    maxY = -Infinity
  for (const stroke of paths)
    for (const { x, y } of stroke) {
      minX = Math.min(minX, x)
      maxX = Math.max(maxX, x)
      minY = Math.min(minY, y)
      maxY = Math.max(maxY, y)
    }
  if (!Number.isFinite(minX + maxX + minY + maxY)) throw new Error('请先书写签名。')
  const x = minX - pad,
    y = minY - pad
  return {
    x,
    y,
    width: maxX - minX + 2 * pad,
    height: maxY - minY + 2 * pad,
    strokes: paths.filter((line) => line.length).map((line) => line.map((p) => ({ x: p.x - x, y: p.y - y }))),
  }
}
export function pathD(strokes: Stroke[]) {
  return strokes
    .map(
      (line) =>
        line.map(({ x, y }, i) => (i ? 'L' : 'M') + x.toFixed(3) + ',' + y.toFixed(3)).join('') +
        (line.length === 1 ? 'l0.01,0' : ''),
    )
    .join('')
}
export function arrow(start: Point, end: Point, weight: number): Stroke[] {
  const dx = end.x - start.x,
    dy = end.y - start.y
  const length = Math.min(Math.hypot(dx, dy) * 0.45, 8 + weight * 2)
  const angle = Math.atan2(dy, dx)
  const tip = (a: number) => ({
    x: end.x - length * Math.cos(angle + a),
    y: end.y - length * Math.sin(angle + a),
  })
  return [
    [start, end],
    [tip(-0.48), end, tip(0.48)],
  ]
}
