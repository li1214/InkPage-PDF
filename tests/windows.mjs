import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { copyFile, mkdir } from 'node:fs/promises'
import { basename, join, resolve } from 'node:path'
import { promisify } from 'node:util'
import { session } from './session.mjs'

assert.equal(process.platform, 'win32', 'Run on Windows to test the actual EXE')
const exe = resolve(process.env.INKPAGE_EXECUTABLE || 'release/win-unpacked/InkPage PDF.exe')
process.env.INKPAGE_EXECUTABLE = exe
process.env.INKPAGE_RESULTS ||= 'test-results/windows'
await import('./desktop.mjs')

const dir = resolve(process.env.INKPAGE_RESULTS, '中文 路径')
await mkdir(dir, { recursive: true })
const pdf = join(dir, '客户 报价单.PDF')
const project = join(dir, '报价 更新.inkpage')
await copyFile('out/ui/sample.pdf', pdf)
await copyFile(resolve(process.env.INKPAGE_RESULTS, '报价修订.inkpage'), project)
const { app, win, click, profile, errors, shot, finish } = await session([pdf])
try {
  await win.waitForSelector('.paper canvas[data-render=ready]')
  assert.equal(await win.locator('.doc-name').textContent(), basename(pdf))
  assert.equal(await win.evaluate(() => window.ink.platform), 'win32')
  assert.equal(await app.evaluate(({ app }) => app.isPackaged), true)
  const second = (file) => promisify(execFile)(exe, ['--user-data-dir=' + profile, file], { timeout: 25000 })
  await click('插入空白页')
  await win.waitForSelector('.dirty')
  await second(project)
  await win.waitForSelector('dialog[open]')
  await click('继续编辑')
  assert.equal(await win.locator('.thumbnail').count(), 4)
  await second(project)
  await click('放弃更改')
  await win.waitForFunction(() => document.querySelectorAll('.layer-name').length === 8)
  assert.equal(await win.locator('.layer-name').last().textContent(), '山川生活馆')
  assert.deepEqual(errors, [])
  await shot('explorer')
  console.log(
    'PASS  Windows file launch, Chinese paths, single instance, unsaved confirmation and project recovery',
  )
} catch (error) {
  await shot('explorer-failure').catch(() => {})
  throw error
} finally {
  await finish()
}
