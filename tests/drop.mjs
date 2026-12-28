// Send real file paths through Chromium's drag pipeline. Unlike setInputFiles,
// this exercises dragover, drop routing, pointer coordinates and Electron IPC.
import assert from 'node:assert/strict'
import { readFile, writeFile } from 'node:fs/promises'
import { PDFDocument, PDFName, rgb } from 'pdf-lib'

export async function verifyDrops({ win, click, shot, ready, save, file, count, print }) {
  const cdp = await win.context().newCDPSession(win)
  const paper = win.getByTestId('paper')
  const source = file('彩色底纹.pdf'),
    png = file('透明 图片.PNG'),
    jpg = file('照片.jpg')
  const project = file('拖入图片.inkpage'),
    result = file('拖入图片.pdf')
  const bad = file('损坏图片.png'),
    locked = file('只读样本.pdf')
  const doc = await PDFDocument.create()
  doc.addPage([600, 800]).drawRectangle({ x: 0, y: 0, width: 600, height: 800, color: rgb(0.4, 0.8, 0.6) })
  doc.addPage([600, 800])
  const original = Buffer.from(await doc.save())
  await writeFile(source, original)
  doc.catalog.set(PDFName.of('Perms'), doc.context.obj({}))
  await writeFile(locked, await doc.save())
  await writeFile(bad, 'Invalid PNG fixture')
  const [alpha, photo] = await win.evaluate(() => {
    const canvas = document.createElement('canvas')
    canvas.width = 96
    canvas.height = 64
    const ctx = canvas.getContext('2d')
    // Opaque, half transparent and fully transparent vertical bands.
    ctx.fillStyle = '#cc3366'
    ctx.fillRect(0, 0, 32, 64)
    ctx.globalAlpha = 0.5
    ctx.fillRect(32, 0, 32, 64)
    const alpha = canvas.toDataURL('image/png')
    ctx.globalAlpha = 1
    ctx.fillStyle = '#146eb4'
    ctx.fillRect(0, 0, 96, 64)
    return [alpha, canvas.toDataURL('image/jpeg')]
  })
  await writeFile(png, Buffer.from(alpha.split(',')[1], 'base64'))
  await writeFile(jpg, Buffer.from(photo.split(',')[1], 'base64'))
  async function drop(files, x = 245, y = 205, tip = false) {
    await win.locator('.busy, dialog[open]').first().waitFor({ state: 'hidden' })
    const data = { items: [], files, dragOperationsMask: 1 }
    for (const type of ['dragEnter', 'dragOver', 'drop']) {
      await cdp.send('Input.dispatchDragEvent', { type, x, y, data })
      // Let the renderer accept this drag before sending the OS drop. CDP can
      // otherwise complete the entire gesture within a single compositor frame.
      if (type === 'dragOver') await win.locator('.app[data-drop]').waitFor()
      if (tip && type === 'dragEnter') {
        await win.waitForSelector('.drop-tip')
        assert.equal(await win.locator('.drop-screen').count(), 0)
      }
    }
    await win.locator('.drop-tip, .drop-screen').first().waitFor({ state: 'hidden' })
  }
  const hasNotice = async (text) => win.getByRole('status').filter({ hasText: text }).waitFor()
  const centered = async (x, y) => {
    const box = await win.locator('.object-box.is-selected').boundingBox()
    assert.ok(Math.abs(box.x + box.width / 2 - x) < 2, 'wrong image x position')
    assert.ok(Math.abs(box.y + box.height / 2 - y) < 2, 'wrong image y position')
  }
  try {
    await click('返回首页')
    await win.waitForSelector('.home')
    await drop([png])
    await hasNotice('请先打开')
    await drop([source])
    await ready()
    await win.locator('.doc-name').filter({ hasText: '彩色底纹.pdf' }).waitFor()
    const bounds = await paper.boundingBox()
    const x = Math.round(bounds.x + bounds.width * 0.32),
      y = Math.round(bounds.y + bounds.height * 0.67)
    await drop([png], x, y, true)
    await count('.paper image', 1)
    await centered(x, y)
    assert.equal(await win.locator('.dirty').count(), 1)
    assert.equal(await win.locator('dialog[open]').count(), 0)
    await shot('drop-alpha')
    await click('撤销')
    await count('.paper image', 0)
    await click('重做')
    await count('.paper image', 1)
    await drop([png, source], x, y)
    await hasNotice('分开拖入')
    await drop([png, bad], x, y)
    await win.locator('.error-panel').filter({ hasText: '无法读取图片' }).waitFor()
    await click('知道了')
    await count('.layer-name', 1)
    await drop([source], x, y)
    await click('继续编辑')
    await count('.paper image', 1)
    await click('第 2 页')
    await click('向右旋转')
    await click('适合宽度')
    await click('放大')
    await click('放大')
    await ready()
    const stage = win.locator('.stage')
    await stage.evaluate((el) => {
      el.scrollLeft = el.scrollWidth
      el.scrollTop = el.scrollHeight
    })
    const rect = await stage.boundingBox()
    const x2 = Math.round(rect.x + rect.width * 0.54),
      y2 = Math.round(rect.y + rect.height * 0.36)
    await drop([jpg], x2, y2)
    await count('.paper image', 1)
    await centered(x2, y2)
    await click('适合页面')
    await ready()
    // Wait for the new zoom and scroll bounds, not an earlier canvas render.
    await win.waitForFunction(() => {
      const paper = document.querySelector('.paper').getBoundingClientRect()
      const stage = document.querySelector('.stage').getBoundingClientRect()
      return (
        paper.right < stage.right &&
        paper.bottom < stage.bottom &&
        !!document.elementFromPoint(paper.right - 4, paper.bottom - 4)?.closest('.paper')
      )
    })
    const edge = await paper.boundingBox()
    await drop([png, jpg], Math.round(edge.x + edge.width - 4), Math.round(edge.y + edge.height - 4))
    await count('.paper image', 3)
    await click('撤销')
    await count('.paper image', 1)
    await click('重做')
    await count('.paper image', 3)
    await print('button', 'submit', '透明图片', 2)
    await save('保存工程', project)
    const book = JSON.parse(await readFile(project, 'utf8'))
    assert.equal(book.pages[0].marks.length, 1)
    const image = book.pages[0].marks[0]
    assert.match(image.image, /^data:image\/png;base64,/)
    assert.ok(Math.abs(image.x + 48 - 192) < 2 && Math.abs(image.y + 32 - 536) < 2)
    assert.equal(book.pages[1].turn, 90)
    assert.equal(book.pages[1].marks.length, 3)
    const [, corner, inset] = book.pages[1].marks
    assert.equal(corner.x + corner.width, 800)
    assert.equal(corner.y + corner.height, 600)
    assert.ok(inset.x < corner.x && inset.y < corner.y, 'edge drops must not completely overlap')
    for (const mark of book.pages[1].marks) {
      assert.equal(mark.turn, 90)
      assert.ok(mark.x >= 0 && mark.y >= 0 && mark.x + mark.width <= 800 && mark.y + mark.height <= 600)
    }
    assert.match(book.pages[1].marks[0].image, /^data:image\/jpeg;base64,/)
    await click('返回首页')
    await win.waitForSelector('.home')
    await drop([project])
    await ready()
    await count('.paper image', 1)
    await drop([png], x, y)
    await count('.paper image', 2)
    await click('撤销')
    await count('.paper image', 1)
    await save('导出 PDF', result)
    const exported = await PDFDocument.load(await readFile(result))
    assert.equal(exported.getPageCount(), 2)
    assert.equal(exported.getPage(1).getRotation().angle, 90)
    const objects = exported.getPage(0).node.Resources().lookup(PDFName.of('XObject'))
    assert.ok(
      objects.values().some((ref) => exported.context.lookup(ref).dict.has(PDFName.of('SMask'))),
      'missing alpha mask',
    )
    await click('第 2 页')
    await count('.paper image', 3)
    await drop([locked])
    await win.waitForSelector('.readonly')
    await ready()
    await drop([png], x, y)
    await hasNotice('无法插入图片')
    await print('shortcut', 'cancel', '只读原件', 2)
    assert.equal(await win.locator('.paper image').count(), 0)
    assert.equal(await win.locator('.dirty').count(), 0)
    assert.deepEqual(await readFile(source), original)
    console.log(
      'PASS  File drops: alpha PNG, JPEG, placement, rotation/zoom, undo, project, export, PDF guard and read-only',
    )
  } finally {
    await cdp.detach()
  }
}
