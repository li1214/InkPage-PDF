import { useRef, useState, type PointerEvent } from 'react'
import { Bold, Check, Delete, Signature, Undo2, Trash2, FileDown } from 'lucide-react'
import {
  type Mark,
  type Stroke,
  type Page,
  viewSize,
  clamp,
  uid,
  constrain,
  resize,
  parseRange,
  sizeAt,
} from '../core/model'
import { normalizeInk, pathD } from '../core/ink'
import { Btn, Modal, Swatches } from './common'

export function TextDialog({
  initial,
  page,
  close,
  apply,
  erase,
}: {
  initial: Mark
  page: Page
  close: () => void
  apply: (mark: Mark) => void
  erase?: () => void
}) {
  const [text, setText] = useState(initial.text ?? '')
  const [size, setSize] = useState(String(Math.round(initial.size! * 10) / 10))
  const [bold, setBold] = useState(!!initial.bold)
  const [color, setColor] = useState(initial.color)
  const [error, setError] = useState('')
  const editing = page.marks.some((m) => m.id === initial.id)
  const title = initial.replaces !== undefined ? '编辑原文' : editing ? '修改文字' : '添加文字'
  async function submit() {
    const value = text.replaceAll('\t', '    ').replaceAll('\r', '')
    if (!value.trim()) return setError('请输入内容。')
    if (!(Number(size) >= 1 && Number(size) <= 300)) return setError('字号范围为 1 到 300 pt。')
    await document.fonts.load('16px InkText')
    const ctx = document.createElement('canvas').getContext('2d')!
    ctx.font = Number(size) + 'px InkText'
    ctx.fontKerning = 'none'
    const lines = value.split('\n')
    const width = Math.max(...lines.map((s) => ctx.measureText(s).width), 2)
    const height = Number(size) * (1.26 + (lines.length - 1) * 1.35)
    const bounds = sizeAt(page, initial.turn)
    if (width > bounds.width + 0.5 || height > bounds.height + 0.5)
      return setError('文字超出页面，请手动换行或减小字号。')
    const next = { ...initial, text: value, color, size: Number(size), bold, width, height }
    if (initial.replaces !== undefined) next.y += initial.size! - next.size
    apply(constrain(next, page))
  }
  return (
    <Modal title={title} close={close}>
      <textarea
        aria-label="文字内容"
        data-focus
        rows={4}
        maxLength={32000}
        spellCheck={false}
        value={text}
        placeholder="输入文字，回车换行"
        onChange={(e) => {
          setText(e.target.value)
          setError('')
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !e.nativeEvent.isComposing) {
            e.preventDefault()
            void submit()
          }
        }}
      />
      <div className="type-style">
        <label>
          字号{' '}
          <input
            value={size}
            type="number"
            aria-label="字号"
            min={1}
            max={300}
            step={1}
            onChange={(e) => setSize(e.target.value)}
          />{' '}
          pt
        </label>
        <Btn label="加粗" icon={Bold} active={bold} onClick={() => setBold(!bold)} />
        <Swatches color={color} choose={setColor} />
      </div>
      {error ? (
        <p className="error" role="alert">
          {error}
        </p>
      ) : (
        <p className="hint">
          {initial.replaces !== undefined
            ? '原文字对象将被替换。新文字使用内置字体，位置和长度可调整。'
            : '使用内置 Noto Sans SC 字体。添加后可以拖动文字或双击修改。'}
        </p>
      )}
      <div className="modal-footer">
        <div>
          {erase && (
            <Btn label="删除原文" icon={Trash2} className="danger" onClick={erase}>
              删除原文
            </Btn>
          )}
        </div>
        <div className="row">
          <Btn label="取消" onClick={close}>
            取消
          </Btn>
          <Btn className="primary" label="应用文字" icon={Check} onClick={submit} disabled={!text.trim()}>
            应用
          </Btn>
        </div>
      </div>
    </Modal>
  )
}
export function SignatureDialog({
  page,
  close,
  apply,
}: {
  page: Page
  close: () => void
  apply: (mark: Mark) => void
}) {
  const [lines, setLines] = useState<Stroke[]>([])
  const [color, setColor] = useState('#1b2838')
  const drawing = useRef(false)
  const pt = (e: PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect()
    return {
      x: clamp(((e.clientX - r.left) * 560) / r.width, 0, 560),
      y: clamp(((e.clientY - r.top) * 210) / r.height, 0, 210),
    }
  }
  function submit() {
    const ink = normalizeInk(lines, 3)
    const view = viewSize(page)
    const scale = Math.min((view.width * 0.28) / ink.width, (view.height * 0.105) / ink.height, 1)
    const mark = resize({ ...ink, kind: 'signature', id: uid(), weight: 1.8, color, turn: page.turn }, scale)
    apply({ ...mark, x: (view.width - mark.width) / 2, y: (view.height - mark.height) / 2 })
  }
  return (
    <Modal title="手写签名" close={close} wide>
      <div className="signature-pad">
        {!lines.length && (
          <div>
            <Signature size={30} />
            在此处签名
          </div>
        )}
        <svg
          role="img"
          aria-label="签名区域"
          viewBox="0 0 560 210"
          onPointerDown={(e) => {
            if (e.button !== 0) return
            e.currentTarget.setPointerCapture(e.pointerId)
            drawing.current = true
            const point = pt(e)
            setLines((l) => [...l, [point]])
          }}
          onPointerMove={(e) => {
            if (!drawing.current || !(e.buttons & 1)) return
            const point = pt(e)
            setLines((l) => [...l.slice(0, -1), [...l.at(-1)!, point]])
          }}
          onPointerCancel={() => (drawing.current = false)}
          onPointerUp={() => (drawing.current = false)}
        >
          <path
            d={pathD(lines)}
            fill="none"
            stroke={color}
            strokeWidth={3.5}
            strokeLinejoin="round"
            strokeLinecap="round"
          />
        </svg>
      </div>
      <div className="between">
        <Swatches color={color} choose={setColor} />
        <div className="row">
          <Btn
            label="撤销一笔"
            icon={Undo2}
            disabled={!lines.length}
            onClick={() => setLines((l) => l.slice(0, -1))}
          >
            撤销一笔
          </Btn>
          <Btn label="清空签名" icon={Delete} disabled={!lines.length} onClick={() => setLines([])}>
            清空
          </Btn>
        </div>
      </div>
      <p className="hint">签名将作为可移动的矢量笔迹插入，不能用于验证签署人身份。</p>
      <div className="modal-footer end">
        <Btn label="取消" onClick={close}>
          取消
        </Btn>
        <Btn
          label="插入签名"
          icon={Check}
          className="primary"
          disabled={!lines.some((l) => l.length > 1)}
          onClick={submit}
        >
          插入签名
        </Btn>
      </div>
    </Modal>
  )
}
export function RangeDialog({
  count,
  index,
  close,
  apply,
}: {
  count: number
  index: number
  close: () => void
  apply: (indexes: number[]) => void
}) {
  const [range, setRange] = useState(String(index + 1))
  const [error, setError] = useState('')
  function submit() {
    try {
      apply(parseRange(range, count))
    } catch (e) {
      setError((e as Error).message)
    }
  }
  return (
    <Modal title="提取页面" close={close}>
      <label className="form-label">页码范围，共 {count} 页</label>
      <input
        className="full"
        aria-label="页码范围"
        data-focus
        value={range}
        onChange={(e) => setRange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') submit()
        }}
      />
      <p className={error ? 'error' : 'hint'}>{error || '例如 1, 3-5。按输入顺序导出，重复页仅保留一次。'}</p>
      <div className="modal-footer end">
        <Btn label="取消" onClick={close}>
          取消
        </Btn>
        <Btn label="导出所选页" icon={FileDown} className="primary" onClick={submit}>
          导出所选页
        </Btn>
      </div>
    </Modal>
  )
}
