// Optional interoperability test. Run scripts/interop.py prepare first.
import { session } from './session.mjs'
import { resolve } from 'node:path'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
const { app, win, button, click, shot, finish } = await session()
const file = (name) => resolve('test-results', name + '.pdf')
const input = file('独立排版-验收'),
  output = file('独立排版-保存'),
  encrypted = file('需要密码')
const original = await readFile(input)
async function pick(file) {
  await app.evaluate(({ dialog }, file) => {
    dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [file] })
  }, file)
  await click('打开文件')
}
try {
  await pick(input)
  await win.waitForSelector('.paper [data-render=ready]')
  assert.ok(await button('复制页面').isDisabled())
  await click('编辑原文')
  await win.waitForSelector('[data-original]')
  await win.locator('[data-original][aria-label="青禾工作室"]').click()
  await win.getByRole('textbox', { name: '文字内容' }).fill('青禾设计部')
  await click('应用文字')
  await win.waitForSelector('.paper [data-render=ready]')
  await app.evaluate(({ dialog }, file) => {
    dialog.showSaveDialog = async () => ({ canceled: false, filePath: file })
  }, output)
  await click('导出 PDF')
  await win.getByRole('status').filter({ hasText: '已导出' }).waitFor({ timeout: 15000 })
  await click('返回首页')
  await pick(output)
  await win.waitForSelector('.paper [data-render=ready]')
  await shot('external')
  await click('编辑原文')
  await win.waitForSelector('[data-original][aria-label="青禾设计部"]')
  assert.equal(await win.locator('[data-original][aria-label="青禾工作室"]').count(), 0)
  await click('第 2 页')
  await win.waitForSelector('.paper [data-render=ready]')
  await pick(encrypted)
  await win.locator('.error-panel').waitFor()
  assert.match(await win.locator('.error-panel').textContent(), /密码保护/)
  await click('知道了')
  assert.match(await win.locator('.doc-name').textContent(), /独立排版-保存/)
  assert.deepEqual(await readFile(input), original)
  console.log(
    'PASS  External bilingual document, original object change and reopen, form restrictions and password protection',
  )
} catch (e) {
  await shot('external-error')
  console.log((await win.locator('body').innerText()).slice(0, 750))
  throw e
} finally {
  await finish()
}
