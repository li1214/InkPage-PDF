import { useEffect, useRef, type ButtonHTMLAttributes, type ReactNode } from 'react'
import {
  ArrowUpRight,
  FileImage,
  Highlighter,
  MousePointer2,
  PenLine,
  ScanText,
  Signature,
  Square,
  Type,
  X,
  Check,
  type LucideIcon,
} from 'lucide-react'
import type { Tool } from '../core/model'
import { palette, highlighters } from '../core/model'

export const icons: Record<Tool, LucideIcon> = {
  select: MousePointer2,
  edit: ScanText,
  text: Type,
  image: FileImage,
  signature: Signature,
  highlight: Highlighter,
  pen: PenLine,
  rectangle: Square,
  arrow: ArrowUpRight,
}
export const isMac = window.ink.platform === 'darwin'
export const cmd = isMac ? '⌘' : 'Ctrl+'
export const shift = isMac ? '⇧' : 'Shift+'
export function Btn({
  label,
  icon: Icon,
  children,
  className = '',
  active,
  size = 17,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  label: string
  icon?: LucideIcon
  active?: boolean
  size?: number
}) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      aria-pressed={active}
      className={'btn ' + className + (!children ? ' square' : '') + (active ? ' active' : '')}
      {...props}
    >
      {Icon && <Icon size={size} strokeWidth={1.8} aria-hidden />}
      {children}
    </button>
  )
}
export function Modal({
  title,
  close,
  children,
  wide = false,
}: {
  title: string
  close: () => void
  children: ReactNode
  wide?: boolean
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    const target = dialog.querySelector<HTMLElement>('[data-focus]')
    target?.focus()
    if (target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement) target.select()
    return () => dialog.close()
  }, [])
  return (
    <dialog
      ref={ref}
      className={wide ? 'modal wide' : 'modal'}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
    >
      <div className="modal-header">
        <h2>{title}</h2>
        <Btn label="关闭对话框" icon={X} onClick={close} />
      </div>
      {children}
    </dialog>
  )
}
export function Swatches({
  color,
  choose,
  bright = false,
}: {
  color: string
  choose: (c: string) => void
  bright?: boolean
}) {
  const colors = bright ? highlighters : palette
  return (
    <div className="swatches" role="group" aria-label="颜色">
      {colors.map((c) => (
        <button
          key={c}
          style={{ background: c, color: bright ? '#14202e' : '#fff' }}
          className={'swatch' + (color.toLowerCase() === c.toLowerCase() ? ' current' : '')}
          type="button"
          aria-label={'选择颜色 ' + c}
          title={c}
          aria-pressed={color.toLowerCase() === c.toLowerCase()}
          onClick={() => choose(c)}
        >
          {color.toLowerCase() === c.toLowerCase() && <Check size={13} strokeWidth={3} />}
        </button>
      ))}
      <label title="自定义颜色" className="swatch custom">
        <input aria-label="自定义颜色" type="color" value={color} onChange={(e) => choose(e.target.value)} />
      </label>
    </div>
  )
}
export function Divider() {
  return <span className="divider" aria-hidden />
}
export function KeyHints({ close }: { close: () => void }) {
  const keys = [
    ['打开文档', cmd + 'O'],
    ['新建 A4 空白页文档', cmd + 'N'],
    ['保存工程', cmd + 'S'],
    ['导出 PDF', cmd + shift + 'S'],
    ['打印当前文档', cmd + 'P'],
    ['查找文字', cmd + 'F'],
    ['撤销 / 重做', cmd + 'Z / ' + cmd + shift + 'Z'],
    ['放大 / 缩小 / 适合页面', cmd + '+ / − / 0'],
    ['选择 / 编辑原文 / 新增文字', 'V / E / T'],
    ['高亮 / 画笔 / 矩形 / 箭头', 'H / P / R / A'],
    ['切换页面', 'Page Up / Page Down'],
    ['移动所选对象', '方向键 · Shift 加速'],
    ['删除对象 / 取消工具', 'Delete / Esc'],
  ]
  return (
    <Modal title="快捷键与使用说明" close={close} wide>
      <div className="help-grid">
        {keys.map(([caption, short]) => (
          <div key={caption}>
            <span>{caption}</span>
            <kbd>{short}</kbd>
          </div>
        ))}
      </div>
      <div className="notice">
        <b>保存工程</b> 会保留原始 PDF 与可编辑的对象，适合自己继续修改。
        <br />
        <b>导出 PDF</b> 会把本次修改写入页面，适合发给其他人。原文替换不具备安全脱敏能力。
        <br />
        <b>打印</b> 直接打印当前编辑结果，无需先保存。打印后仍需保存想要保留的修改。
        <br />
        <b>插入图片</b> 可将 PNG、JPEG 等图片直接拖到页面上，松开后拖动图片或缩放右下角手柄。
        <br />
        <b>编辑原文</b> 适用于可识别的文本对象。它使用内置字体，扫描图、转曲文字和部分复杂排版无法直接改字。
      </div>
      <div className="modal-footer">
        <span className="muted">InkPage PDF {window.ink.version} · MIT</span>
        <Btn label="知道了" className="primary" onClick={close}>
          知道了
        </Btn>
      </div>
    </Modal>
  )
}
