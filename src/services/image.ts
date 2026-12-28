import type { Mark, Page } from '../core/model'
import { uid, viewSize } from '../core/model'
export async function imageMark(file: File, page: Page): Promise<Mark> {
  if (!['image/png', 'image/jpeg'].includes(file.type) || file.size > 24 * 1024 * 1024)
    throw new Error('请选择不超过 24 MB 的 PNG 或 JPEG 图片。')
  const bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' })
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
    canvas.getContext('2d')!.drawImage(bitmap, 0, 0, canvas.width, canvas.height)
    const image = canvas.toDataURL(file.type, 0.95)
    if (image.length >= 48 * 1024 * 1024) throw new Error('图片过大，请减小尺寸。')
    return {
      id: uid(),
      kind: 'image',
      width,
      height,
      turn: page.turn,
      image,
      color: '#000000',
      weight: 1,
      x: (view.width - width) / 2,
      y: (view.height - height) / 2,
    }
  } finally {
    bitmap.close()
  }
}
