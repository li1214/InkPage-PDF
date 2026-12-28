import { test } from 'node:test'
import assert from 'node:assert/strict'
import { dropPoint, isImageFile } from '../src/services/image'

test('file drops recognize PNG and JPEG with and without MIME information', () => {
  for (const name of ['签章 图.PNG', '截图.png', 'photo.JPG', 'preview.jpeg', '照片.webp']) {
    assert.ok(isImageFile({ name, type: '' }))
  }
  assert.ok(isImageFile({ name: 'screenshot', type: 'image/png' }))
  for (const name of ['image.png.pdf', 'document.inkpage', 'photo.png.txt', 'folder']) {
    assert.equal(isImageFile({ name, type: '' }), false)
  }
})

test('drop coordinates use the displayed page rectangle after zoom, scroll and rotation', () => {
  const view = { width: 800, height: 600 }
  assert.deepEqual(dropPoint(view, { left: -150, top: -55, width: 1200, height: 900 }, { x: 150, y: 95 }), {
    x: 200,
    y: 100,
  })
  assert.deepEqual(dropPoint(view, undefined, { x: 50, y: 50 }), { x: 400, y: 300 })
  assert.deepEqual(dropPoint(view, { left: 0, top: 0, width: 0, height: 0 }, { x: 1, y: 5 }), {
    x: 400,
    y: 300,
  })
})
