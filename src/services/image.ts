import type { Mark, Page, Point, Size } from '../core/model'
import { constrain, uid, viewSize } from '../core/model'

// Finder and Explorer can supply an empty MIME type. Use the name for routing
// in that case. Decoding is still required before anything is added to a page.
export const imageAccept = 'image/png,image/jpeg,image/webp,image/gif,image/bmp,image/avif'
const rasterExtension = /\.(png|jpe?g|jpe|jfif|webp|gif|bmp|avif)$/i
type FileInfo = Pick<File, 'name' | 'type'>
export const isImageFile = (file: FileInfo) =>
  file.type.startsWith('image/') ||
  rasterExtension.test(file.name) ||
  /\.(heic|heif|tiff?|svg|ico)$/i.test(file.name)

// PDF objects use the rotated page's coordinate system. The client rectangle
// already reflects zoom, scrolling and the visible side panels.
export function dropPoint(
  view: Size,
  rect: Pick<DOMRect, 'left' | 'top' | 'width' | 'height'> | undefined,
  client: Point,
): Point {
  if (!rect || rect.width <= 0 || rect.height <= 0) return { x: view.width / 2, y: view.height / 2 }
  return {
    x: ((client.x - rect.left) * view.width) / rect.width,
    y: ((client.y - rect.top) * view.height) / rect.height,
  }
}

export async function imageMark(file: File, page: Page, center?: Point): Promise<Mark> {
  if (!imageAccept.split(',').includes(file.type) && !rasterExtension.test(file.name))
    throw new Error('暂不支持该图片格式。请使用 PNG、JPEG、WebP、GIF、BMP 或 AVIF 图片。')
  if (file.size > 24 * 1024 * 1024) throw new Error('单张图片不能超过 24 MB。')
  let bitmap: ImageBitmap
  try {
    bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' })
  } catch {
    throw new Error('无法读取图片，请检查文件是否已下载完整，或换用 PNG、JPEG 图片。')
  }
  try {
    const view = viewSize(page)
    const scale = Math.min((view.width * 0.45) / bitmap.width, (view.height * 0.45) / bitmap.height, 1)
    const width = bitmap.width * scale,
      height = bitmap.height * scale
    // Normalize EXIF orientation, strip camera metadata and bound embedded images.
    const canvas = document.createElement('canvas')
    const quality = Math.min(1, 3000 / Math.max(bitmap.width, bitmap.height))
    canvas.width = Math.max(1, Math.round(bitmap.width * quality))
    canvas.height = Math.max(1, Math.round(bitmap.height * quality))
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('图片处理失败，请减小图片尺寸后重试。')
    ctx.drawImage(bitmap, 0, 0, canvas.width, canvas.height)
    // The project and PDF writers accept PNG and JPEG. Keep transparency for
    // other formats by rasterizing the first frame into a PNG.
    const jpeg = file.type === 'image/jpeg' || (!file.type && /\.(jpe?g|jpe|jfif)$/i.test(file.name))
    const image = canvas.toDataURL(jpeg ? 'image/jpeg' : 'image/png', 0.95)
    if (image === 'data:,' || image.length >= 48 * 1024 * 1024) throw new Error('图片过大，请减小尺寸。')
    return constrain(
      {
        id: uid(),
        kind: 'image',
        width,
        height,
        turn: page.turn,
        image,
        color: '#000000',
        weight: 1,
        x: (center?.x ?? view.width / 2) - width / 2,
        y: (center?.y ?? view.height / 2) - height / 2,
      },
      page,
    )
  } finally {
    bitmap.close()
  }
}
