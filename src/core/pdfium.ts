import { init, type WrappedPdfiumModule } from '@embedpdf/pdfium'
import { orientation, rotatePoint, type Page, type TextRun } from './model'

export type Removal = { index: number; removed: number[] }

export async function initialize(wasmBinary: ArrayBuffer) {
  // Emscripten's environment encoder expects ASCII even when the host path is Chinese.
  const api = await init({ wasmBinary, thisProgram: 'inkpage' } as Parameters<typeof init>[0])
  api.PDFiumExt_Init()
  return new TextEngine(api)
}

// The worker owns the WASM heap. No native address is ever stored in a project.
// Reopen the pristine source for every transaction so undo and duplicate pages
// do not refer to mutated object indexes.
class TextEngine {
  constructor(private api: WrappedPdfiumModule) {}
  private buffer<T>(size: number, run: (address: number) => T): T {
    const { malloc, free } = this.api.pdfium.wasmExports
    const addr = malloc(size)
    if (!addr) throw new Error('内存不足，请缩小文档后重试。')
    try {
      return run(addr)
    } finally {
      free(addr)
    }
  }
  private document<T>(data: Uint8Array, run: (doc: number) => T): T {
    const a = this.api
    return this.buffer(data.length, (addr) => {
      a.pdfium.HEAPU8.set(data, addr)
      const doc = a.FPDF_LoadMemDocument(addr, data.length, '')
      if (!doc) throw new Error('无法解析 PDF 原文。请检查文件是否加密或损坏。')
      try {
        return run(doc)
      } finally {
        a.FPDF_CloseDocument(doc)
      }
    })
  }
  private page<T>(doc: number, index: number, run: (page: number) => T): T {
    const page = this.api.FPDF_LoadPage(doc, index)
    if (!page) throw new Error('无法读取第 ' + (index + 1) + ' 页。')
    try {
      return run(page)
    } finally {
      this.api.FPDF_ClosePage(page)
    }
  }
  inspect(data: Uint8Array, desc: Pick<Page, 'index' | 'width' | 'height' | 'left' | 'bottom'>): TextRun[] {
    const a = this.api
    return this.document(data, (doc) =>
      this.page(doc, desc.index, (page) => {
        const textPage = a.FPDFText_LoadPage(page)
        if (!textPage) return []
        try {
          return this.buffer(48, (p) => {
            const runs: TextRun[] = []
            const count = a.FPDFPage_CountObjects(page)
            const floats = (n: number) => Array.from(a.pdfium.HEAPF32.subarray(p / 4, p / 4 + n))
            for (let index = 0; index < count; index++) {
              const obj = a.FPDFPage_GetObject(page, index)
              if (!obj || a.FPDFPageObj_GetType(obj) !== 1) continue
              // Exclude invisible OCR layers, clipping text and skewed matrices.
              if (![0, 1, 2].includes(a.FPDFTextObj_GetTextRenderMode(obj))) continue
              if (!a.FPDFPageObj_GetBounds(obj, p, p + 4, p + 8, p + 12)) continue
              const [left, bottom, right, top] = floats(4)
              if (!a.FPDFPageObj_GetMatrix(obj, p)) continue
              const [xx, xy, yx, yy, tx, ty] = floats(6)
              const angle = (Math.atan2(xy, xx) * 180) / Math.PI
              const snapped = Math.round(angle / 90) * 90
              const scaleX = Math.hypot(xx, xy),
                scaleY = Math.hypot(yx, yy)
              if (
                Math.abs(angle - snapped) > 0.1 ||
                xx * yy - xy * yx <= 0 ||
                Math.abs(xx * yx + xy * yy) > scaleX * scaleY * 0.005
              )
                continue
              const turn = orientation(snapped)
              if (!a.FPDFTextObj_GetFontSize(obj, p)) continue
              const size = floats(1)[0] * scaleY
              if (!Number.isFinite(size) || size < 1 || size > 300) continue
              const anchor = rotatePoint({ x: tx - desc.left, y: desc.height + desc.bottom - ty }, desc, turn)
              let color = '#17202d'
              if (a.FPDFPageObj_GetFillColor(obj, p, p + 4, p + 8, p + 12)) {
                const colors = Array.from(a.pdfium.HEAPU32.subarray(p / 4, p / 4 + 4))
                if (!colors[3]) continue
                color =
                  '#' +
                  colors
                    .slice(0, 3)
                    .map((c) => c.toString(16).padStart(2, '0'))
                    .join('')
              }
              const bytes = a.FPDFTextObj_GetText(obj, textPage, 0, 0)
              if (bytes < 4 || bytes > 64000) continue
              const text = this.buffer(bytes, (addr) => {
                const len = a.FPDFTextObj_GetText(obj, textPage, addr, bytes)
                if (len < 4 || len > bytes) return ''
                return new TextDecoder('utf-16le').decode(a.pdfium.HEAPU8.subarray(addr, addr + len - 2))
              })
              if (!text.trim() || /[\u0000-\u001f\ufffd]/.test(text)) continue
              const font = a.FPDFTextObj_GetFont(obj)
              const bold =
                a.FPDFTextObj_GetTextRenderMode(obj) === 2 || (!!font && a.FPDFFont_GetWeight(font) >= 600)
              const width = Math.max(size * 0.4, turn % 180 ? top - bottom : right - left)
              if (!Number.isFinite(width + anchor.x + anchor.y)) continue
              runs.push({
                index,
                text,
                size,
                color,
                turn,
                bold,
                x: anchor.x,
                y: anchor.y - size,
                width,
                height: size * 1.26,
              })
            }
            return runs
          })
        } finally {
          a.FPDFText_ClosePage(textPage)
        }
      }),
    )
  }
  remove(data: Uint8Array, changes: Removal[]) {
    const a = this.api
    if (changes.every((c) => !c.removed.length)) return data
    return this.document(data, (doc) => {
      for (const change of changes) {
        if (!change.removed.length) continue
        this.page(doc, change.index, (page) => {
          // Removing from the end keeps all lower indexes stable.
          for (const i of [...new Set(change.removed)].sort((x, y) => y - x)) {
            const obj = a.FPDFPage_GetObject(page, i)
            if (!obj || a.FPDFPageObj_GetType(obj) !== 1 || !a.FPDFPage_RemoveObject(page, obj))
              throw new Error('原文字对象发生变化，已停止导出以保护原件。')
            a.FPDFPageObj_Destroy(obj)
          }
          if (!a.FPDFPage_GenerateContent(page)) throw new Error('页面重建失败，原件保持不变。')
        })
      }
      const writer = a.PDFiumExt_OpenFileWriter()
      if (!writer) throw new Error('无法创建 PDF 写入缓冲区。')
      try {
        if (!a.FPDF_SaveAsCopy(doc, writer, 2)) throw new Error('PDF 保存失败。')
        const length = a.PDFiumExt_GetFileWriterSize(writer)
        if (length < 8) throw new Error('生成的文档为空。')
        return this.buffer(length, (p) => {
          a.PDFiumExt_GetFileWriterData(writer, p, length)
          const copy = a.pdfium.HEAPU8.slice(p, p + length)
          if (copy[0] !== 37 || copy[1] !== 80) throw new Error('导出文件校验失败。')
          return copy
        })
      } finally {
        a.PDFiumExt_CloseFileWriter(writer)
      }
    })
  }
}
