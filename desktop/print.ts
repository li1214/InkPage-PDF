import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'
import { session, WebContentsView, type BrowserWindow, type WebContents } from 'electron'
import { safeName, validateOutput } from './files'

const viewerURL = 'chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/index.html'
type Result = 'submitted' | 'cancelled'
let active = false
let spool: Electron.Session | undefined

// This non-persistent partition has no application preload, filesystem URLs,
// external traffic or downloads. Only the current in-memory PDF is served.
function printSession() {
  if (spool) return spool
  const ses = session.fromPartition('inkpage-print', { cache: false })
  ses.setPermissionCheckHandler(() => false)
  ses.setPermissionRequestHandler((_w, _p, cb) => cb(false))
  ses.on('will-download', (e) => e.preventDefault())
  ses.webRequest.onBeforeRequest(
    { urls: ['http://*/*', 'https://*/*', 'ws://*/*', 'wss://*/*', 'file://*/*', 'ftp://*/*'] },
    (_details, cb) => cb({ cancel: true }),
  )
  spool = ses
  return ses
}

async function loadPdf(contents: WebContents, url: string) {
  await contents.loadURL(url)
  // Chromium's top frame finishes before its PDF extension and plugin. Printing
  // at that point produces a single blank sheet. Check only the bundled viewer
  // from the pinned Electron version, and fail closed if it never becomes ready.
  while (!contents.isDestroyed()) {
    const frame = contents.mainFrame.framesInSubtree.find((f) => f.url === viewerURL)
    if (frame && !frame.isDestroyed()) {
      const state = await frame.executeJavaScript("document.querySelector('pdf-viewer')?.loadState_")
      if (state === 'success') return
      if (state === 'failed') throw new Error('打印预览加载失败，请检查文档内容。')
    }
    await delay(60)
  }
  throw new Error('打印窗口已关闭。')
}

function showDialog(contents: WebContents) {
  return new Promise<Result>((resolve, reject) => {
    contents.print(
      { silent: false, printBackground: true, usePrinterDefaultPageSize: true },
      (success, reason) => {
        if (success) resolve('submitted')
        else if (/cancel/i.test(reason)) resolve('cancelled')
        else if (/no printers|enumerate printers/i.test(reason))
          reject(new Error('未找到可用的打印机。请在系统设置中添加或连接打印机后重试。'))
        else reject(new Error('未能提交打印任务，请检查打印机连接、纸张和打印设置。'))
      },
    )
  })
}

export async function printPdf(owner: BrowserWindow, name: string, data: Uint8Array): Promise<Result> {
  validateOutput('pdf', data)
  if (active) throw new Error('已有打印任务正在处理，请稍后再试。')
  const ses = printSession()
  const url =
    'inkpage://print/' +
    randomUUID() +
    '/' +
    encodeURIComponent(safeName(name, 'pdf').replace(/[\uD800-\uDFFF]/gu, '_'))
  const view = new WebContentsView({
    webPreferences: {
      session: ses,
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      webSecurity: true,
      webviewTag: false,
      plugins: true,
      backgroundThrottling: false,
      spellcheck: false,
    },
  })
  const contents = view.webContents
  let rejectStop!: (reason: Error) => void
  const stopped = new Promise<never>((_, reject) => {
    rejectStop = reject
  })
  const abort = () => rejectStop(new Error('打印预览意外关闭，请重试。'))
  let timer: ReturnType<typeof setTimeout> | undefined
  active = true
  try {
    ses.protocol.handle('inkpage', (request) => {
      if (request.url !== url || request.method !== 'GET') return new Response(null, { status: 403 })
      return new Response(data as Uint8Array<ArrayBuffer>, {
        headers: {
          'Content-Type': 'application/pdf',
          'Content-Disposition': 'inline',
          'Content-Length': String(data.byteLength),
          'Cache-Control': 'no-store',
          'X-Content-Type-Options': 'nosniff',
        },
      })
    })
    contents.setWindowOpenHandler(() => ({ action: 'deny' }))
    contents.on('will-navigate', (e) => e.preventDefault())
    contents.on('will-redirect', (e) => e.preventDefault())
    contents.once('render-process-gone', abort)
    contents.once('destroyed', abort)
    owner.once('closed', abort)
    // Attach to the editor so the system dialog belongs to its window. Only
    // the PDF view is printed, regardless of zoom, scroll or selected objects.
    view.setVisible(false)
    view.setBounds({ x: 0, y: 0, width: 900, height: 720 })
    owner.contentView.addChildView(view)
    timer = setTimeout(() => rejectStop(new Error('打印预览加载超时，请重试。')), 60000)
    await Promise.race([loadPdf(contents, url), stopped])
    clearTimeout(timer)
    // No deadline on the user's system dialog.
    return await Promise.race([showDialog(contents), stopped])
  } finally {
    clearTimeout(timer)
    active = false
    owner.removeListener('closed', abort)
    contents.removeListener('destroyed', abort)
    contents.removeListener('render-process-gone', abort)
    ses.protocol.unhandle('inkpage')
    if (!owner.isDestroyed()) owner.contentView.removeChildView(view)
    if (!contents.isDestroyed()) contents.close()
  }
}
