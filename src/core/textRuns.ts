import type { TextRun } from './model'

export type EditRun = TextRun & { indexes: number[] }

// CoreText, browsers and some print drivers split a word into several PDF text
// objects. Only join consecutive, forward-moving fragments on the same baseline.
// Coordinates are in the text's own frame, also for rotated pages.
function adjacent(previous: TextRun, next: TextRun) {
  if (
    previous.index + 1 !== next.index ||
    previous.turn !== next.turn ||
    previous.bold !== next.bold ||
    previous.color !== next.color
  )
    return false
  const size = previous.size
  if (Math.abs(size - next.size) > 0.03 || Math.abs(previous.y - next.y) > size * 0.045) return false
  const gap = next.x - (previous.x + previous.width)
  if (next.x <= previous.x || gap < -size * 0.18 || gap > size * 0.38) return false
  // Avoid concatenating two separately positioned Latin words or table numbers.
  if (gap > size * 0.18 && /[a-z0-9]$/i.test(previous.text) && /^[a-z0-9]/i.test(next.text)) return false
  return true
}

export function editableRuns(runs: TextRun[], removed: number[], combine: boolean): EditRun[] {
  const omitted = new Set(removed)
  const output: EditRun[] = []
  let previous: TextRun | undefined
  for (const run of runs) {
    if (omitted.has(run.index)) continue
    const group = output.at(-1)
    if (
      combine &&
      group &&
      previous &&
      adjacent(previous, run) &&
      Math.abs(group.y - run.y) <= group.size * 0.045 &&
      group.text.length + run.text.length <= 32000
    ) {
      group.width = Math.max(group.width, run.x + run.width - group.x)
      group.text += run.text
      group.indexes.push(run.index)
    } else {
      output.push({ ...run, indexes: [run.index] })
    }
    previous = run
  }
  // PDFium can append a synthetic separator before the next column.
  // Keep internal spaces, including those between two segments of a phrase.
  for (const group of output) group.text = group.text.trimEnd()
  return output
}
