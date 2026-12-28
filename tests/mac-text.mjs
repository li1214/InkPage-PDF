import { session } from './session.mjs'
import { join } from 'node:path'
import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
const { app, win, click, finish, shot, output, errors } = await session()
async function find(text, present) {
  await click('查找')
  await win.getByRole('searchbox').fill(text)
  if (present) {
    await win.locator('.find-hit').waitFor()
    await win.locator('.findbar').getByText('1 / 1', { exact: true }).waitFor()
  } else {
    await win.getByText('无结果', { exact: true }).waitFor()
  }
  await click('关闭查找')
}
try {
  await win.waitForSelector('.home-example canvas[data-render=ready]')
  await app.evaluate(
    ({ dialog }, paths) => {
      dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [paths[0]] })
      dialog.showSaveDialog = async () => ({ canceled: false, filePath: paths[1] })
    },
    [join(output, '系统排版.pdf'), join(output, '改字核验.pdf')],
  )
  const source = join(output, '系统排版.pdf')
  const original = await readFile(source)
  await click('打开文件')
  await win.waitForSelector('.paper canvas[data-render=ready]')
  await find('松岚工作室', true)
  await find('Mac-Office-2026', true)
  await find('数量与金额', true)
  await click('编辑原文')
  await win.waitForSelector('[data-original]')
  const names = await win
    .locator('[data-original]')
    .evaluateAll((els) => els.map((e) => e.getAttribute('aria-label')))
  console.log('CoreText objects', names)
  if (!names.includes('松岚工作室')) throw Error('Client name not a single object')
  await win.locator('[data-original][aria-label="松岚工作室"]').click()
  await win.getByRole('textbox', { name: '文字内容' }).fill('沐光工作室')
  await click('应用文字')
  await win.waitForSelector('.paper [data-render=ready]')
  await find('松岚工作室', false)
  await find('沐光工作室', true)
  await click('导出 PDF')
  await win.getByRole('status').filter({ hasText: '已导出' }).waitFor()
  await shot('converted')
  assert.deepEqual(await readFile(source), original)
  assert.deepEqual(errors, [])
  console.log(
    'PASS  CoreText fixture search, grouped edit, old and new name checks, export and source protection',
  )
} finally {
  await finish()
}
