import { test } from 'node:test'
import assert from 'node:assert/strict'
import { findText } from '../src/core/search'
import { blankPage } from '../src/core/model'

const page = { ...blankPage(), width: 595, height: 842 }
const piece = (str: string, x: number, width: number, y = 667, hasEOL = false) => ({
  str,
  transform: [16, 0, 0, 16, x, y],
  width,
  height: 16,
  hasEOL,
})

test('search spans adjacent system font chunks and maps the match to the right glyphs', () => {
  const pieces = [piece('松岚', 181, 32), piece('⼯', 213, 16), piece('作室', 229, 32)]
  const [whole] = findText(page, pieces, '松岚工作室')
  assert.equal(whole.x, 181)
  assert.equal(whole.width, 80)
  const [partial] = findText(page, pieces, '岚工作')
  assert.equal(partial.x, 197)
  assert.equal(partial.width, 48)
  assert.equal(findText(page, [piece('本⻚⾦额', 163, 64)], '本页金额').length, 1)
  assert.equal(
    findText(page, [piece('Mac-O', 113, 44), piece('ﬃ', 157, 12), piece('ce', 169, 12)], 'OFFICE').length,
    1,
  )
  assert.equal(findText(page, [piece('ＡＢＣ', 120, 48)], 'abc').length, 1)
})

test('search respects line and column boundaries, rotations, crops and repeated matches', () => {
  const right = piece('文', 26, 16)
  for (const pieces of [
    [piece('原', 10, 16, 667, true), right],
    [piece('原', 10, 16, 642), right],
    [piece('原', 10, 16), piece('文', 290, 16)],
    [piece('原', 10, 16), piece(' ', 26, 155), piece('文', 181, 16)],
  ])
    assert.equal(findText(page, pieces, '原 文').length + findText(page, pieces, '原文').length, 0)
  const rotated = [{ ...right, str: '原文原文', width: 64, transform: [0, 16, -16, 0, 50, 220] }]
  const found = findText({ ...page, left: 10, bottom: 20 }, rotated, '原文')
  assert.deepEqual(
    found.map((h) => [h.turn, h.x, h.width]),
    [
      [90, 200, 32],
      [90, 232, 32],
    ],
  )
  assert.equal(
    findText(page, [piece('签', 10, 16), piece(' ', 26, 5), piece('名', 31, 16)], '签 名').length,
    1,
  )
  assert.equal(findText(page, [piece('原文', 10, 32)], '  ').length, 0)
})
