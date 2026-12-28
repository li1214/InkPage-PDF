import type { Book, Page, TextRun } from './model'
import type { FileData } from './document'
import type { Removal } from './pdfium'

export type Tasks = {
  open: { in: FileData[]; out: Book }
  project: { in: Book; out: Uint8Array }
  export: { in: Book; out: Uint8Array }
  print: { in: Book; out: Uint8Array }
  inspect: {
    in: { data: Uint8Array; page: Pick<Page, 'index' | 'width' | 'height' | 'left' | 'bottom'> }
    out: TextRun[]
  }
  remove: { in: { data: Uint8Array; changes: Removal[] }; out: Uint8Array }
}
export type Job = { [K in keyof Tasks]: { id: number; task: K; params: Tasks[K]['in'] } }[keyof Tasks]
