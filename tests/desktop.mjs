import { session } from './session.mjs'
import { verifyDrops } from './drop.mjs'
import { printChecks } from './print.mjs'
import assert from 'node:assert/strict'
import { readFile, writeFile, copyFile, readdir } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { PDFDocument } from 'pdf-lib'
const { app, win, click, finish, shot, button, output, errors } = await session()
const paper = win.getByTestId('paper')
const layers = win.locator('.layer-name')
const list = win.locator('.thumbnail')
const ready = () => win.waitForSelector('.paper canvas[data-render=ready]')
const count = async (which, n) => {
  await win.waitForFunction(({ which, n }) => document.querySelectorAll(which).length === n, { which, n })
}
const noDialog = async () => {
  await win.locator('.busy').waitFor({ state: 'hidden', timeout: 20000 })
  const msg = await win
    .locator('.error-panel')
    .textContent({ timeout: 100 })
    .catch(() => null)
  if (msg) throw new Error(msg)
}
const choose = async (action) =>
  app.evaluate(({ dialog }, action) => {
    // Substitute only the OS picker response. File I/O, validation and IPC are real.
    if (action.open)
      dialog.showOpenDialog = async () => ({ filePaths: action.open, canceled: !action.open.length })
    if ('save' in action)
      dialog.showSaveDialog = async () => ({ filePath: action.save, canceled: !action.save })
  }, action)
async function save(name, file) {
  await choose({ save: file })
  await click(name)
  await noDialog()
  if (file)
    await win
      .getByRole('status')
      .filter({ hasText: file.split(/[\\/]/).at(-1) })
      .waitFor()
}
async function open(file) {
  await choose({ open: [file] })
  await click('打开文件')
  await noDialog()
  await ready()
}
const xy = async (x, y) => {
  const r = await paper.boundingBox()
  return [r.x + (r.width * x) / 595, r.y + (r.height * y) / 842]
}
async function drag(points) {
  await win.mouse.move(...points[0])
  await win.mouse.down()
  for (const p of points.slice(1)) await win.mouse.move(...p, { steps: 7 })
  // Allow Chromium to paint the final native selection before releasing the mouse.
  await win.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))),
  )
  await win.mouse.up()
}
const draw = async (tool, points) => {
  await click(tool)
  await win.waitForSelector(
    '.tool-' + { 高亮: 'highlight', 矩形: 'rectangle', 箭头: 'arrow', 画笔: 'pen' }[tool],
  )
  const total = await layers.count()
  await drag(await Promise.all(points.map((p) => xy(...p))))
  await count('.layer-name', total + 1)
}
const editText = async (value, size) => {
  const editor = win.getByRole('textbox', { name: '文字内容' })
  await editor.fill(value)
  if (size) await win.getByRole('spinbutton', { name: '字号' }).fill(String(size))
  await click('应用文字')
  await win.locator('dialog').waitFor({ state: 'hidden' })
}
const file = (name) => join(output, name)
const project = file('报价修订.inkpage'),
  copy = file('核对结果.pdf'),
  part = file('提取页面.pdf'),
  merged = file('合并旋转.pdf')
const oldFile = file('本地输入.pdf')
await copyFile(resolve('out/ui/sample.pdf'), oldFile)
await writeFile(file('坏文件.pdf'), 'not a PDF')
const originalBytes = await readFile(oldFile)
const requested = []
win.on('request', (r) => {
  if (/^https?:/.test(r.url())) requested.push(r.url())
})
try {
  await win.evaluate(() => {
    window.gestures = []
    for (const key of [
      'pointerdown',
      'pointermove',
      'pointerup',
      'lostpointercapture',
      'pointercancel',
      'blur',
    ])
      document.addEventListener(
        key,
        (event) => {
          if (event.type === 'pointermove' && !event.buttons) return
          window.gestures.push(
            [
              key,
              event.clientX,
              event.clientY,
              event.pointerId,
              event.buttons,
              event.target.tagName,
              event.target.getAttribute?.('class'),
            ].join(' '),
          )
          if (window.gestures.length > 30) window.gestures.shift()
        },
        true,
      )
  })
  await win.waitForSelector('.home-example canvas[data-render=ready]', { timeout: 60000 })
  assert.equal(await win.evaluate(() => typeof window.require), 'undefined')
  const print = await printChecks({ app, win, click, file })
  await shot('home')
  await click('快捷键和操作说明')
  await click('知道了')
  await click('打开示例')
  await ready()
  await win.waitForSelector('.thumbnail:last-child canvas[data-render=ready]')
  assert.equal(await list.count(), 3)
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(980, 650))
  await win.waitForFunction(() => innerWidth <= 1000)
  const fits = await win.evaluate(() =>
    ['.title', '.toolbar', '.inspector', '.statusbar'].every((s) => {
      const element = document.querySelector(s)
      return element.scrollWidth <= element.clientWidth + 1
    }),
  )
  assert.ok(fits, 'controls should fit the smallest window')
  await shot('compact')
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setContentSize(1350, 900))
  await win.waitForFunction(() => innerWidth >= 1100)
  await ready()
  await shot('editor')
  const heading = win.locator('.select-text span').filter({ hasText: '设计服务报价单' }).first()
  await heading.waitFor()
  await win.evaluate(() => document.fonts.ready)
  const title = await heading.boundingBox()
  await drag([
    [title.x + 1, title.y + title.height * 0.5],
    [title.x + title.width - 1, title.y + title.height * 0.5],
  ])
  assert.equal(await win.evaluate(() => getSelection().toString()), '设计服务报价单')
  await click('高亮选区')
  await count('.layer-name', 1)
  await click('撤销')
  await count('.layer-name', 0)
  console.log('PASS  Select and highlight Chinese document text')
  await click('编辑原文')
  await win.waitForSelector('[data-original]')
  assert.ok((await win.locator('[data-original]').count()) >= 35)
  await shot('editable')
  await win.locator('[data-original][aria-label="栖岸生活馆"]').click()
  await shot('edit-dialog')
  await editText('山川生活馆')
  await ready()
  await count('.layer-name', 1)
  await click('撤销')
  await count('.layer-name', 0)
  await click('重做')
  await count('.layer-name', 1)
  await click('查找')
  const find = win.getByRole('searchbox')
  await find.fill('栖岸生活馆')
  await win.getByText('无结果', { exact: true }).waitFor()
  await find.fill('项目交付计划')
  await win.locator('.find-hit').waitFor()
  await win.waitForSelector('.thumbnail:nth-child(2).current')
  await find.fill('山川生活馆')
  await win.waitForSelector('.thumbnail:nth-child(1).current')
  await click('关闭查找')
  console.log('PASS  Original text replacement, undo, redo and cross-page search')
  await click('添加文字')
  await win.mouse.click(...(await xy(410, 717)))
  await editText('2026.09.15', 12)
  await count('.layer-name', 2)
  await win.locator('.object-box.is-selected').dblclick()
  await editText('2026.09.16', 12)
  await draw('高亮', [
    [48, 614],
    [342, 634],
  ])
  await draw('矩形', [
    [418, 507],
    [533, 545],
  ])
  await draw('箭头', [
    [400, 570],
    [448, 546],
  ])
  await draw('画笔', [
    [184, 677],
    [209, 681],
    [240, 671],
  ])
  await count('.layer-name', 6)
  await click('签名')
  const pad = await win.getByRole('img', { name: '签名区域' }).boundingBox()
  await drag(
    [
      [58, 140],
      [137, 45],
      [125, 139],
      [181, 87],
      [200, 117],
      [279, 104],
      [310, 155],
    ].map(([x, y]) => [pad.x + x, pad.y + y]),
  )
  await shot('signature')
  await click('插入签名')
  await count('.layer-name', 7)
  const obj = win.locator('.object-box.is-selected')
  const sig = await obj.boundingBox()
  await drag([[sig.x + sig.width / 2, sig.y + sig.height / 2], await xy(187, 700)])
  const moved = await obj.boundingBox()
  assert.ok(moved.y > sig.y + 30)
  await win.locator('input[type=file]').setInputFiles(resolve('assets/icon.png'))
  await count('.layer-name', 8)
  const box = await obj.boundingBox()
  const corner = await win.locator('.resize-handle').boundingBox()
  await drag([
    [corner.x + 4, corner.y + 4],
    [box.x + box.width * 0.18, box.y + box.height * 0.18],
  ])
  const smaller = await obj.boundingBox()
  assert.ok(smaller.width < box.width * 0.3)
  await drag([[smaller.x + smaller.width / 2, smaller.y + smaller.height / 2], await xy(519, 648)])
  await click('复制对象')
  await count('.layer-name', 9)
  await click('下移一层')
  await click('上移一层')
  await click('删除对象')
  await count('.layer-name', 8)
  assert.equal(await win.locator('.object-box.is-selected').count(), 0)
  await shot('annotations')
  await print('button', 'cancel', '编辑结果', 3)
  await count('.layer-name', 8)
  await print('menu', 'fail')
  await print('button', 'offline')
  await count('.layer-name', 8)
  console.log(
    'PASS  Add/edit text, freehand, arrow, rectangle, highlight, signature, image/resize and layers',
  )
  await click('返回首页')
  await click('继续编辑')
  await save('保存工程', null)
  assert.equal(await win.locator('.dirty').count(), 1)
  await save('保存工程', project)
  assert.equal(await win.locator('.dirty').count(), 0)
  const payload = JSON.parse(await readFile(project, 'utf8'))
  assert.equal(payload.pages[0].marks.length, 8)
  assert.equal(payload.pages[0].marks[0].text, '山川生活馆')
  await save('导出 PDF', copy)
  assert.equal((await PDFDocument.load(await readFile(copy))).getPageCount(), 3)
  await click('提取页面')
  await win.getByRole('textbox', { name: '页码范围' }).fill('4')
  await click('导出所选页')
  assert.match(await win.locator('dialog .error').textContent(), /页码/)
  await win.getByRole('textbox', { name: '页码范围' }).fill('3, 1')
  await save('导出所选页', part)
  assert.equal((await PDFDocument.load(await readFile(part))).getPageCount(), 2)
  await click('返回首页')
  await open(project)
  await count('.layer-name', 8)
  assert.equal(await layers.last().textContent(), '山川生活馆')
  await click('第 2 页')
  await click('向右旋转')
  await click('复制页面')
  await count('.thumbnail', 4)
  await click('上移页面')
  await click('下移页面')
  await click('删除页面')
  await count('.thumbnail', 3)
  await click('插入空白页')
  await count('.thumbnail', 4)
  await choose({ open: [part] })
  await click('追加 PDF')
  await noDialog()
  await count('.thumbnail', 6)
  await print('shortcut', 'submit', '合并旋转', 6)
  await save('导出 PDF', merged)
  const m = await PDFDocument.load(await readFile(merged))
  assert.equal(m.getPageCount(), 6)
  assert.equal(m.getPage(1).getRotation().angle, 90)
  console.log(
    'PASS  Guard unsaved work, cancel save, save and reopen project, extract range, merge, rotate, insert, duplicate, reorder and delete',
  )
  await open(oldFile)
  await click('放大')
  await click('缩小')
  await click('适合宽度')
  await click('适合页面')
  await click('属性面板')
  await click('页面缩略图')
  await click('属性面板')
  await click('页面缩略图')
  await choose({ save: oldFile })
  await click('导出 PDF')
  await win.locator('.error-panel').waitFor()
  assert.match(await win.locator('.error-panel').textContent(), /原件/)
  await click('知道了')
  assert.deepEqual(await readFile(oldFile), originalBytes)
  await choose({ open: [file('坏文件.pdf')] })
  await click('打开文件')
  await win.locator('.error-panel').waitFor()
  assert.match(await win.locator('.error-panel').textContent(), /文件头/)
  await click('知道了')
  await ready()
  await click('返回首页')
  await click('清除最近记录')
  await click('新建空白文档')
  await count('.thumbnail', 1)
  assert.equal(await button('删除页面').isDisabled(), true)
  await win.keyboard.press('t')
  await win.waitForSelector('.tool-text')
  await win.mouse.click(...(await xy(85, 150)))
  await editText('快捷键验证')
  await count('.layer-name', 1)
  await print('menu', 'submit', '空白起稿', 1)
  const mod = process.platform === 'darwin' ? 'Meta' : 'Control'
  await win.keyboard.press(mod + '+z')
  await count('.layer-name', 0)
  await win.keyboard.press(mod + '+Shift+z')
  await count('.layer-name', 1)
  if (process.platform === 'win32') {
    await win.keyboard.press('Control+z')
    await count('.layer-name', 0)
    await win.keyboard.press('Control+y')
    await count('.layer-name', 1)
  }
  await click('撤销')
  await count('.layer-name', 0)
  await save('导出 PDF', file('空白页.pdf'))
  assert.equal((await PDFDocument.load(await readFile(file('空白页.pdf')))).getPageCount(), 1)
  assert.deepEqual(
    (await readdir(output)).filter((x) => x.endsWith('.tmp')),
    [],
  )
  if (process.platform === 'darwin') {
    // Finder is outside Playwright. Deliver its native event at the application
    // boundary, then exercise the real queue, file I/O and unsaved-work dialog.
    const finderOpen = (path) =>
      app.evaluate(({ app }, path) => {
        app.emit('open-file', { preventDefault() {} }, path)
      }, path)
    await finderOpen(oldFile)
    await win.locator('.doc-name').filter({ hasText: '本地输入.pdf' }).waitFor()
    await ready()
    await click('编辑原文')
    await win.locator('[data-original][aria-label="栖岸生活馆"]').click()
    await click('删除原文')
    await win.locator('.select-text').getByText('设计服务报价单', { exact: true }).waitFor()
    assert.equal(await win.locator('.select-text').getByText('栖岸生活馆').count(), 0)
    await click('恢复本页原文')
    await win.locator('.select-text').getByText('栖岸生活馆').waitFor()
    await click('签名')
    await finderOpen(project)
    await win.getByRole('dialog', { name: '手写签名' }).waitFor()
    await click('取消')
    await click('继续编辑')
    assert.match(await win.locator('.doc-name').textContent(), /本地输入/)
    await finderOpen(project)
    await click('放弃更改')
    await count('.layer-name', 8)
    await ready()
    assert.equal(await layers.last().textContent(), '山川生活馆')
    console.log('PASS  macOS open-file during a modal, unsaved guard, original text deletion and restoration')
  }
  await verifyDrops({ win, click, shot, ready, save, file, count, print })
  assert.equal(
    win.workers().filter((w) => w.url().endsWith('/pdf.worker.mjs')).length,
    1,
    'use one shared PDF parser',
  )
  assert.deepEqual(requested, [])
  assert.deepEqual(errors, [])
  console.log(
    'PASS  Native file bridge, zoom, panels, source protection, invalid input, recent files, blank A4 and local-only requests',
  )
} catch (e) {
  console.log(await win.evaluate(() => window.gestures))
  await shot('error').catch(() => {})
  console.error((await win.locator('body').innerText()).slice(0, 1400))
  throw e
} finally {
  await finish()
}
