import {
  app,
  BrowserWindow,
  Menu,
  dialog,
  ipcMain,
  protocol,
  session,
  type IpcMainInvokeEvent,
  type MenuItemConstructorOptions,
} from 'electron'
import { basename, extname, join, resolve, sep } from 'node:path'
import { readFile } from 'node:fs/promises'
import { randomUUID } from 'node:crypto'
import { Files, allowed, atomicWrite, safeName, validateOutput } from './files'
import { printPdf } from './print'
import { windowsDocuments } from './windows'
import type { Command, Recent, SaveKind } from '../src/bridge'

const title = 'InkPage PDF'
const mac = process.platform === 'darwin'
const windows = process.platform === 'win32'
const start = 'inkpage://local/index.html'
const files = new Files()
let win: BrowserWindow | null = null
let modified = false,
  ready = false
let waiting: string[] = []
app.setName(title)
protocol.registerSchemesAsPrivileged([
  {
    scheme: 'inkpage',
    privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true, stream: true },
  },
])
function enqueue(paths: string[]) {
  waiting.push(...paths)
  if (ready && win) {
    if (win.isMinimized()) win.restore()
    win.show()
    win.focus()
    if (paths.length) send('external')
  }
}
const primary = !windows || app.requestSingleInstanceLock()
if (windows && primary) {
  app.setAppUserModelId('io.github.li1214.inkpagepdf')
  enqueue(windowsDocuments(process.argv.slice(1)))
  app.on('second-instance', (_event, argv) => enqueue(windowsDocuments(argv.slice(1))))
}
app.on('open-file', (event, path) => {
  event.preventDefault()
  if (allowed(path)) enqueue([path])
})
app.on('window-all-closed', () => app.quit())
function send(command: Command) {
  win?.webContents.send('command', command)
}
function valid(event: Electron.IpcMainEvent | IpcMainInvokeEvent) {
  return (
    !!win &&
    event.sender === win.webContents &&
    event.senderFrame === win.webContents.mainFrame &&
    event.senderFrame.url === start
  )
}
const recentFile = () => join(app.getPath('userData'), 'recent-files.json')
type Entry = Recent & { path: string }
async function recent(): Promise<Entry[]> {
  try {
    const entries = JSON.parse(await readFile(recentFile(), 'utf8'))
    return entries
      .filter((x: Entry) => x && typeof x.path === 'string' && allowed(x.path) && typeof x.id === 'string')
      .slice(0, 10)
  } catch {
    return []
  }
}
async function remember(paths: string[]) {
  const entries = paths.map((path) => ({
    path,
    id: randomUUID(),
    name: basename(path),
    modified: Date.now(),
  }))
  const rest = (await recent()).filter((e) => !paths.includes(e.path))
  await atomicWrite(recentFile(), Buffer.from(JSON.stringify([...entries, ...rest].slice(0, 10)))).catch(
    () => {},
  )
}
async function read(paths: string[]) {
  if (!paths.length) return []
  const input = await files.read(paths)
  await remember(paths)
  return input
}
function registerHandlers() {
  function handle(key: string, fn: (...args: any[]) => unknown) {
    ipcMain.handle(key, async (e, ...args) => {
      if (!valid(e)) throw new Error('请求来源无效。')
      try {
        return await fn(...args)
      } catch (err) {
        const code = (err as NodeJS.ErrnoException).code
        if (code === 'ENOENT') throw new Error('找不到该文件，它可能已移动或更名。')
        if (code === 'EACCES' || code === 'EPERM') throw new Error('没有访问权限，请选择其他位置。')
        if (code === 'ENOSPC') throw new Error('磁盘空间不足，文件未写入。')
        throw err
      }
    })
  }
  handle('pick', async (merge: boolean) => {
    const result = await dialog.showOpenDialog(win!, {
      title: merge ? '选择要追加的 PDF' : '打开 PDF 或工程',
      filters: [
        {
          name: merge ? 'PDF 文档' : 'PDF 和 InkPage 工程',
          extensions: merge ? ['pdf'] : ['pdf', 'inkpage'],
        },
      ],
      properties: ['openFile', 'multiSelections'],
    })
    return result.canceled ? [] : read(result.filePaths)
  })
  handle('drop', (paths: string[]) => read(paths))
  handle('recent', async () => (await recent()).map(({ id, name, modified }) => ({ id, name, modified })))
  handle('reopen', async (id: string) => {
    const entry = (await recent()).find((e) => e.id === id)
    if (!entry) throw new Error('最近记录已失效，请重新选择文件。')
    return read([entry.path])
  })
  handle('clearRecent', () => atomicWrite(recentFile(), Buffer.from('[]')))
  handle('pending', () => {
    ready = true
    const batch = waiting
    waiting = []
    return read([...new Set(batch)])
  })
  handle('print', (name: string, data: Uint8Array) => printPdf(win!, name, data))
  handle('save', async (kind: SaveKind, name: string, data: Uint8Array) => {
    validateOutput(kind, data)
    const project = kind === 'project'
    const result = await dialog.showSaveDialog(win!, {
      title: project ? '保存可编辑工程' : '导出 PDF 副本',
      defaultPath: safeName(name, kind),
      filters: [{ name: project ? 'InkPage 工程' : 'PDF 文档', extensions: [project ? 'inkpage' : 'pdf'] }],
      properties: ['showOverwriteConfirmation', 'createDirectory'],
    })
    if (result.canceled || !result.filePath) return null
    await files.write(result.filePath, kind, data)
    if (project) await remember([result.filePath])
    return basename(result.filePath)
  })
  ipcMain.on('dirty', (e, value) => {
    if (valid(e)) {
      modified = !!value
      if (mac) win?.setDocumentEdited(modified)
    }
  })
}
function menu() {
  const item = (label: string, accelerator: string, command: Command) => ({
    label,
    accelerator,
    click: () => send(command),
  })
  const rule = { type: 'separator' } as const
  const template: MenuItemConstructorOptions[] = []
  if (mac)
    template.push({
      label: title,
      submenu: [
        { label: '关于 ' + title, role: 'about' },
        rule,
        { label: '隐藏 ' + title, role: 'hide' },
        { label: '隐藏其他', role: 'hideOthers' },
        { label: '全部显示', role: 'unhide' },
        rule,
        { label: '退出 ' + title, role: 'quit' },
      ],
    })
  template.push(
    {
      label: '文件',
      submenu: [
        item('打开…', 'CmdOrCtrl+O', 'open'),
        item('新建空白文档', 'CmdOrCtrl+N', 'blank'),
        item('追加 PDF…', 'CmdOrCtrl+Shift+O', 'merge'),
        rule,
        item('保存工程…', 'CmdOrCtrl+S', 'save'),
        item('导出 PDF…', 'CmdOrCtrl+Shift+S', 'export'),
        item('打印…', 'CmdOrCtrl+P', 'print'),
        rule,
        item('返回首页', 'CmdOrCtrl+Shift+H', 'home'),
        { label: '关闭窗口', role: 'close' },
      ],
    },
    {
      label: '编辑',
      submenu: [
        item('撤销', 'CmdOrCtrl+Z', 'undo'),
        item('重做', windows ? 'Ctrl+Y' : 'CmdOrCtrl+Shift+Z', 'redo'),
        rule,
        { role: 'cut', label: '剪切' },
        { role: 'copy', label: '拷贝' },
        { role: 'paste', label: '粘贴' },
        { role: 'selectAll', label: '全选' },
        rule,
        item('查找', 'CmdOrCtrl+F', 'find'),
      ],
    },
    {
      label: '显示',
      submenu: [
        item('放大', 'CmdOrCtrl+=', 'zoomIn'),
        item('缩小', 'CmdOrCtrl+-', 'zoomOut'),
        item('适合页面', 'CmdOrCtrl+0', 'fit'),
        rule,
        { label: '切换全屏', role: 'togglefullscreen' },
      ],
    },
  )
  if (mac)
    template.push({
      label: '窗口',
      submenu: [
        { label: '最小化', role: 'minimize' },
        { label: '缩放', role: 'zoom' },
      ],
    })
  template.push({ label: '帮助', submenu: [item('快捷键和操作说明', 'CmdOrCtrl+/', 'help')] })
  Menu.setApplicationMenu(Menu.buildFromTemplate(template))
}
async function startApp() {
  const root = join(__dirname, 'ui')
  const types: Record<string, string> = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript',
    '.mjs': 'text/javascript',
    '.css': 'text/css',
    '.wasm': 'application/wasm',
    '.svg': 'image/svg+xml',
    '.ttf': 'font/ttf',
    '.pdf': 'application/pdf',
    '.png': 'image/png',
    '.txt': 'text/plain; charset=utf-8',
  }
  const csp =
    "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; font-src 'self' blob: data:; img-src 'self' blob: data:; worker-src 'self' blob:; connect-src 'self' blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
  protocol.handle('inkpage', async (request) => {
    try {
      const url = new URL(request.url)
      const file = resolve(root, decodeURIComponent(url.pathname.slice(1)))
      if (url.host !== 'local' || !file.startsWith(root + sep) || request.method !== 'GET')
        return new Response(null, { status: 403 })
      const data = await readFile(file)
      return new Response(new Uint8Array(data), {
        headers: {
          'Content-Type': types[extname(file)] || 'application/octet-stream',
          'Content-Security-Policy': csp,
          'X-Content-Type-Options': 'nosniff',
        },
      })
    } catch {
      return new Response(null, { status: 404 })
    }
  })
  const ses = session.defaultSession
  ses.setPermissionCheckHandler(() => false)
  ses.setPermissionRequestHandler((_w, _p, cb) => cb(false))
  ses.webRequest.onBeforeRequest(
    { urls: ['http://*/*', 'https://*/*', 'ws://*/*', 'wss://*/*'] },
    (_details, cb) => cb({ cancel: true }),
  )
  registerHandlers()
  menu()
  win = new BrowserWindow({
    title,
    width: 1350,
    height: 900,
    minWidth: 980,
    minHeight: 650,
    show: false,
    backgroundColor: '#f7f8fa',
    ...(mac
      ? { titleBarStyle: 'hiddenInset' as const, trafficLightPosition: { x: 18, y: 19 } }
      : { autoHideMenuBar: true, useContentSize: true }),

    webPreferences: {
      preload: join(__dirname, 'preload.cjs'),
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
      spellcheck: false,
      webviewTag: false,
    },
  })
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  win.webContents.on('will-navigate', (e) => e.preventDefault())
  win.on('close', (event) => {
    if (
      modified &&
      dialog.showMessageBoxSync(win!, {
        type: 'warning',
        message: '有尚未保存的更改',
        detail: '关闭将丢失本次未保存的编辑。',
        buttons: ['继续编辑', '放弃更改并关闭'],
        defaultId: 0,
        cancelId: 0,
      }) !== 1
    )
      event.preventDefault()
  })
  win.on('closed', () => {
    win = null
    ready = false
  })
  win.once('ready-to-show', () => win?.show())
  await win.loadURL(start)
}
if (!primary) app.quit()
else
  app
    .whenReady()
    .then(startApp)
    .catch((e) => {
      dialog.showErrorBox('启动失败', String(e))
      app.quit()
    })
