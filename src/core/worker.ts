import { initialize } from './pdfium'
import { exportPdf, printablePdf } from './export'
import { inspectPdf, joinBooks } from './document'
import { saveProject, loadProject } from './project'
import type { Book } from './model'
import type { Job } from './rpc'

async function asset(file: string) {
  const res = await fetch(new URL(file, import.meta.url))
  if (!res.ok) throw new Error('无法读取内置资源 ' + file)
  return res.arrayBuffer()
}
let pdfium: ReturnType<typeof initialize> | undefined
const engine = () => (pdfium ??= asset('pdfium.wasm').then(initialize))
let fontData: Promise<Uint8Array> | undefined
const font = () => (fontData ??= asset('NotoSansSC-Regular.ttf').then((a) => new Uint8Array(a)))
async function handle(job: Job) {
  switch (job.task) {
    case 'open': {
      const files = job.params
      if (files.some((f) => /\.inkpage$/i.test(f.name))) {
        if (files.length !== 1) throw new Error('工程文件请单独打开。')
        return loadProject(files[0].data)
      }
      const books: Book[] = []
      for (const file of files) books.push(await inspectPdf(file))
      return joinBooks(books)
    }
    case 'project':
      return saveProject(job.params)
    case 'inspect':
      return (await engine()).inspect(job.params.data, job.params.page)
    case 'remove':
      return (await engine()).remove(job.params.data, job.params.changes)
    case 'print':
    case 'export': {
      const build = job.task === 'print' ? printablePdf : exportPdf
      return build(job.params, {
        font,
        remove: async (data, changes) => (await engine()).remove(data, changes),
      })
    }
  }
}
self.onmessage = async ({ data: job }: MessageEvent<Job>) => {
  try {
    const result = await handle(job)
    self.postMessage(
      { id: job.id, result },
      { transfer: result instanceof Uint8Array ? [result.buffer] : [] },
    )
  } catch (e) {
    if (e instanceof WebAssembly.RuntimeError) pdfium = undefined
    self.postMessage({ id: job.id, error: e instanceof Error ? e.message : '文档处理失败，请检查文件。' })
  }
}
