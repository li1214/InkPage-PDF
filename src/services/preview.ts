import {
  getDocument,
  GlobalWorkerOptions,
  PDFWorker,
  type PDFDocumentProxy,
  type PDFPageProxy,
} from 'pdfjs-dist'
import { task } from './engine'
import type { Source, Page } from '../core/model'
import { findText, searchKey, type Hit } from '../core/search'
export type { Hit } from '../core/search'
const asset = (file: string) => new URL(file, import.meta.url).href
GlobalWorkerOptions.workerSrc = asset('pdf.worker.mjs')
// Leave the parser warm between files and edited-page previews. An externally
// supplied PDFWorker keeps separate document ports. Destroying each loading task
// releases its document data without recompiling the parser for the next edit.
let parser: PDFWorker | undefined
function sharedWorker() {
  if (!parser || parser.destroyed) {
    const worker = new PDFWorker()
    worker.promise.catch(() => {
      if (parser === worker) parser = undefined
      worker.destroy()
    })
    parser = worker
  }
  return parser
}
type Entry = { value: Promise<PDFDocumentProxy>; users: number; bytes: number }
const cache = new Map<string, Entry>()
function release(entry: Entry) {
  void entry.value.then((doc) => doc.loadingTask.destroy()).catch(() => {})
}
function cleanup(limit: number) {
  let bytes = [...cache.values()].reduce((sum, e) => sum + e.bytes, 0)
  for (const [key, entry] of cache) {
    if (cache.size <= limit && bytes <= 160 * 1024 * 1024) return
    // Closing a document must evict even the pages currently being painted.
    // Their last active reader will release the corresponding document port.
    if (entry.users && limit > 0) continue
    bytes -= entry.bytes
    cache.delete(key)
    if (!entry.users) release(entry)
  }
}
export const closePreviews = () => cleanup(0)

async function load(source: Source, page: Page) {
  const data = page.removed.length
    ? await task('remove', { data: source.data, changes: [{ index: page.index, removed: page.removed }] })
    : source.data.slice()
  // PDF.js transfers its input buffer. Never detach the editor's source.
  return getDocument({
    worker: sharedWorker(),
    data,
    cMapUrl: asset('cmaps/'),
    cMapPacked: true,
    wasmUrl: asset('wasm/'),
    iccUrl: asset('iccs/'),
    standardFontDataUrl: asset('standard_fonts/'),
    useWorkerFetch: true,
    useSystemFonts: true,
    enableXfa: false,
    maxImageSize: 64000000,
    canvasMaxAreaInBytes: 96000000,
  }).promise
}
export async function withPage<T>(source: Source, page: Page, fn: (pdf: PDFPageProxy) => Promise<T>) {
  const key = source.id + (page.removed.length ? ':' + page.index + ':' + page.removed.join(',') : '')
  const entry = cache.get(key) ?? { value: load(source, page), users: 0, bytes: source.data.length }
  entry.users++
  cache.delete(key)
  cache.set(key, entry)
  try {
    const doc = await entry.value.catch((e) => {
      if (cache.get(key) === entry) cache.delete(key)
      throw e
    })
    const pdf = await doc.getPage(page.index + 1)
    return await fn(pdf)
  } finally {
    entry.users--
    if (!entry.users && cache.get(key) !== entry) release(entry)
    cleanup(5)
  }
}
export async function matchPage(page: Page, source: Source | undefined, term: string): Promise<Hit[]> {
  const hits: Hit[] = []
  const search = searchKey(term.trim())
  if (!search) return hits
  for (const mark of page.marks) {
    if (mark.kind === 'text' && searchKey(mark.text!).includes(search)) hits.push({ ...mark, page: page.id })
  }
  if (!source) return hits
  return withPage(source, page, async (pdf) => {
    const { items } = await pdf.getTextContent()
    return hits.concat(
      findText(
        page,
        items.filter((item) => 'str' in item),
        term,
      ),
    )
  })
}
