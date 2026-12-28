import { open, rename, stat, unlink, realpath } from 'node:fs/promises'
import { basename, extname, dirname, join } from 'node:path'
import { randomUUID } from 'node:crypto'
import type { SaveKind } from '../src/bridge'
import type { FileData } from '../src/core/document'
const MiB = 1024 * 1024
export async function atomicWrite(filename: string, data: Uint8Array) {
  const tmp = join(dirname(filename), '.inkpage-' + randomUUID() + '.tmp')
  const handle = await open(tmp, 'wx', 0o600)
  try {
    try {
      await handle.writeFile(data)
      await handle.sync()
    } finally {
      await handle.close()
    }
    await rename(tmp, filename)
  } catch (err) {
    await unlink(tmp).catch(() => {})
    throw err
  }
}
export const allowed = (file: string) => ['.pdf', '.inkpage'].includes(extname(file).toLowerCase())
export function safeName(title: string, kind: SaveKind) {
  const name = basename(String(title))
    .replace(/\.(pdf|inkpage)$/i, '')
    .replace(/[\\/:*?"<>|\x00-\x1f]/g, '_')
    .slice(0, 70)
    .trim()
  const clean = name.replace(/[. ]+$/, '') || '未命名文档'
  // Windows interprets these stems as devices even with an extension.
  const stem = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(clean) ? '_' + clean : clean
  return stem + (kind === 'pdf' ? '.pdf' : '.inkpage')
}
export function validateOutput(kind: SaveKind, data: Uint8Array) {
  if (
    !['pdf', 'project'].includes(kind) ||
    !(data instanceof Uint8Array) ||
    !data.length ||
    data.length > 256 * MiB
  )
    throw new Error('文件内容为空、格式错误或超过 256 MB。')
  const head = Buffer.from(data.subarray(0, 64)).toString()
  if (kind === 'pdf' ? !head.startsWith('%PDF-') : !head.startsWith('{"format":"inkpage-project"'))
    throw new Error('输出内容与所选文件格式不符。')
}
// Never overwrite a PDF used as an input, including aliases on a case-insensitive volume.
export class Files {
  private opened = new Set<string>()
  async read(paths: string[]): Promise<FileData[]> {
    if (paths.length > 100) throw new Error('一次最多选择 100 份文件。')
    const result: FileData[] = []
    let total = 0
    for (const path of paths) {
      if (!path || !allowed(path)) throw new Error('请打开 PDF 或 InkPage 工程文件。')
      const handle = await open(path, 'r')
      try {
        const info = await handle.stat()
        const pdf = extname(path).toLowerCase() === '.pdf'
        total += info.size
        if (!info.isFile() || total > (pdf ? 128 : 256) * MiB)
          throw new Error('请检查文件，PDF 总大小上限为 128 MB，工程上限为 256 MB。')
        result.push({ name: basename(path), data: await handle.readFile() })
        if (pdf) this.opened.add(info.dev + ':' + info.ino)
      } finally {
        await handle.close()
      }
    }
    return result
  }
  async write(path: string, kind: SaveKind, data: Uint8Array) {
    validateOutput(kind, data)
    const ext = kind === 'pdf' ? '.pdf' : '.inkpage'
    if (extname(path).toLowerCase() !== ext) throw new Error('请使用 ' + ext + ' 文件扩展名。')
    let info
    try {
      info = await stat(path)
    } catch (e) {
      if ((e as NodeJS.ErrnoException).code !== 'ENOENT') throw e
    }
    if (info && this.opened.has(info.dev + ':' + info.ino))
      throw new Error('为保护当前打开的原件，请使用新文件名导出。')
    if (info && extname(await realpath(path)).toLowerCase() !== ext)
      throw new Error('请选择真实文件路径，避免覆盖链接。')
    await atomicWrite(path, data)
  }
}
