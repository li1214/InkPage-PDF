import { test } from 'node:test'
import assert from 'node:assert/strict'
import { editableRuns } from '../src/core/textRuns'
import type { TextRun } from '../src/core/model'

const base: TextRun = {
  index: 3,
  text: '松岚',
  x: 181,
  y: 159,
  width: 31,
  height: 20,
  size: 16,
  color: '#192736',
  bold: false,
  turn: 0,
}
const next: TextRun = { ...base, index: 4, text: '工', x: 213, width: 14.9 }
const last: TextRun = { ...base, index: 5, text: '作室', x: 229, width: 30 }

test('join consecutive CJK text fragments without changing the source or losing object identity', () => {
  for (const turn of [0, 90, 180, 270] as const) {
    const runs = [base, next, last].map((r) => ({ ...r, turn }))
    const before = structuredClone(runs)
    const result = editableRuns(runs, [], true)
    assert.equal(result.length, 1)
    assert.deepEqual(result[0], { ...base, turn, width: 78, text: '松岚工作室', indexes: [3, 4, 5] })
    assert.deepEqual(runs, before)
    assert.deepEqual(
      editableRuns(runs, [4], true).map((r) => r.indexes),
      [[3], [5]],
    )
    assert.deepEqual(editableRuns(runs, [3, 4, 5], true), [])
    assert.deepEqual(
      editableRuns(runs, [], false).map((r) => r.text),
      ['松岚', '工', '作室'],
    )
  }
})

test('omit trailing column separators without collapsing internal word spaces', () => {
  const runs = [
    { ...base, text: 'PDF ' },
    { ...next, text: 'file ' },
  ]
  assert.equal(editableRuns(runs, [], true)[0].text, 'PDF file')
  assert.deepEqual(
    editableRuns(runs, [], false).map((r) => r.text),
    ['PDF', 'file'],
  )
  assert.equal(runs[0].text, 'PDF ')
})

test('keep distinct columns, styles, directions, lines and skipped objects separate', () => {
  for (const change of [
    { x: 255 },
    { x: 185 },
    { x: 174 },
    { y: 162 },
    { color: '#ff0011' },
    { size: 15 },
    { bold: true },
    { index: 5 },
    { turn: 90 as const },
  ]) {
    const result = editableRuns([base, { ...next, ...change }], [], true)
    assert.equal(result.length, 2, JSON.stringify(change))
  }
  assert.equal(
    editableRuns(
      [
        { ...base, text: 'Cost' },
        { ...next, x: 216, text: '18' },
      ],
      [],
      true,
    ).length,
    2,
  )
  assert.equal(editableRuns([{ ...base, text: 'a'.repeat(32000) }, next], [], true).length, 2)
})
