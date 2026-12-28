// Run the actual menu/keyboard/button, worker, IPC and isolated Chromium PDF
// viewer. Replace only the final printer handoff, so CI never uses a printer.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { PDFDocument } from 'pdf-lib'

export async function printChecks({ app, win, click, file }) {
  const accelerator = await app.evaluate(({ BrowserWindow, Menu }) => {
    const owner = BrowserWindow.getAllWindows()[0]
    const item = Menu.getApplicationMenu()
      .items.find((i) => i.label === '文件')
      .submenu.items.find((i) => i.label === '打印…')
    const state = (globalThis.printFixture = { item })
    Object.defineProperty(Object.getPrototypeOf(owner.webContents), 'print', {
      configurable: true,
      async value(options, callback) {
        const job = state.job
        if (!job) throw new Error('Unexpected print request')
        job.calls++
        try {
          const view = owner.contentView.children.find((v) => v.webContents === this)
          job.isolated =
            this.getOwnerBrowserWindow() === owner &&
            view?.getVisible() === false &&
            this.session !== owner.webContents.session &&
            !this.session.isPersistent() &&
            this.getURL().startsWith('inkpage://print/') &&
            options.silent === false &&
            options.printBackground
          if (!job.isolated) throw new Error('Expected an isolated PDF and a mandatory print dialog')
          if (job.path) {
            const bytes = await this.printToPDF({ preferCSSPageSize: true, printBackground: true })
            process.getBuiltinModule('node:fs').writeFileSync(job.path, bytes)
          }
          if (job.result === 'cancel') callback(false, 'Print job canceled')
          else if (job.result === 'offline') callback(false, 'No printers available on the network')
          else if (job.result === 'fail') callback(false, 'Invalid printer settings')
          else callback(true, '')
        } catch (e) {
          job.error = String(e)
          callback(false, 'Print job failed')
        }
      },
    })
    return item.accelerator
  })
  assert.equal(accelerator, 'CmdOrCtrl+P')
  return async (trigger, result, label, pages) => {
    const dirty = await win.locator('.dirty').count()
    const recent = await win.evaluate(() => window.ink.recent())
    const path = label ? file('打印-' + label + '.pdf') : null
    await app.evaluate(
      ({ dialog }, { path, result }) => {
        const state = globalThis.printFixture
        state.job = { path, result, calls: 0, saves: 0 }
        state.save = dialog.showSaveDialog
        dialog.showSaveDialog = async () => {
          state.job.saves++
          return { canceled: true }
        }
      },
      { path, result },
    )
    if (trigger === 'shortcut')
      await win.keyboard.press(process.platform === 'darwin' ? 'Meta+p' : 'Control+p')
    else if (trigger === 'menu') await app.evaluate(() => globalThis.printFixture.item.click())
    else await click('打印')
    const expected = {
      fail: '未能提交打印任务',
      offline: '未找到可用的打印机',
      cancel: '已取消打印',
      submit: '已提交打印任务',
    }
    const failure = result === 'fail' || result === 'offline'
    const outcome = win
      .locator('.toast')
      .filter({ hasText: expected[result] })
      .or(win.locator('.error-panel'))
    await outcome.waitFor({ timeout: 70000 })
    const job = await app.evaluate(({ BrowserWindow, dialog, session }) => {
      const state = globalThis.printFixture
      dialog.showSaveDialog = state.save
      const owner = BrowserWindow.getAllWindows()[0]
      const remaining = owner.contentView.children.some((v) =>
        v.webContents?.getURL().startsWith('inkpage://print/'),
      )
      const served = session.fromPartition('inkpage-print').protocol.isProtocolHandled('inkpage')
      return { ...state.job, remaining, served }
    })
    assert.equal(job.error, undefined)
    assert.equal(job.calls, 1)
    assert.equal(job.saves, 0)
    assert.equal(job.isolated, true)
    assert.equal(job.remaining, false)
    assert.equal(job.served, false)
    assert.ok((await outcome.textContent()).includes(expected[result]))
    if (failure) await click('知道了')
    assert.equal(await win.locator('.dirty').count(), dirty)
    assert.deepEqual(await win.evaluate(() => window.ink.recent()), recent)
    if (path) assert.equal((await PDFDocument.load(await readFile(path))).getPageCount(), pages)
    console.log(
      'PASS  Direct print',
      trigger,
      result,
      label || 'settings error',
      'without saving or changing dirty state',
    )
  }
}
