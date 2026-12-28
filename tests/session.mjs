import { _electron as electron } from 'playwright'
import { mkdtemp, mkdir, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
export async function session(files = []) {
  const profile = await mkdtemp(join(tmpdir(), 'inkpage-test-'))
  const target = process.env.INKPAGE_EXECUTABLE
  const output = resolve(process.env.INKPAGE_RESULTS || 'test-results')
  await mkdir(output, { recursive: true })
  const app = await electron.launch({
    ...(target ? { executablePath: resolve(target) } : {}),
    args: [...(target ? [] : ['.']), '--user-data-dir=' + profile, ...files],
    timeout: 60000,
  })
  const errors = []
  app.process().stderr.on('data', (d) => {
    const msg = String(d)
    if (!msg.includes('DevTools listening on')) console.error(msg.slice(0, 1000))
  })
  const win = await app.firstWindow({ timeout: 45000 })
  // The Windows compositor needs a visible window for screenshot capture.
  await app.evaluate(({ BrowserWindow }) => {
    const window = BrowserWindow.getAllWindows()[0]
    window.webContents.setBackgroundThrottling(false)
    if (process.platform === 'win32') {
      window.showInactive()
    } else {
      // On the Mac keep the host user's pointer out of the test, including
      // late ready-to-show events and subsequent Finder requests.
      window.on('show', () => window.hide())
      window.hide()
    }
  })
  // Cold launches under translation and on hosted machines need time to start a PDF worker.
  win.setDefaultTimeout(30000)
  console.log(
    'Electron',
    await app.evaluate(() => [process.versions.electron, process.platform, process.arch].join(' ')),
  )
  win.on('console', (m) => {
    if (['error', 'warning'].includes(m.type())) console.log(m.type(), m.text().slice(0, 800))
  })
  win.on('pageerror', (e) => {
    errors.push(String(e))
    console.error(String(e))
  })
  const shot = async (name) =>
    win.screenshot({ path: join(output, name + '.png'), animations: 'disabled', scale: 'css' })
  const button = (name) => win.getByRole('button', { name, exact: true })
  const click = async (name) => button(name).click()
  const finish = async () => {
    try {
      await app.evaluate(({ dialog }) => {
        dialog.showMessageBoxSync = () => 1
      })
      await app.close()
    } finally {
      await rm(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 150 })
    }
  }
  return { app, win, profile, output, errors, shot, button, click, finish }
}
