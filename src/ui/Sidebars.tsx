import { useEffect, useRef, useState } from 'react'
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronUp,
  ClipboardCopy,
  Copy,
  FileOutput,
  Files,
  Layers3,
  Pencil,
  Plus,
  RotateCcw,
  RotateCw,
  Trash2,
  Undo2,
  X,
} from 'lucide-react'
import {
  clamp,
  constrain,
  resize,
  sizeAt,
  titleFor,
  tools,
  viewSize,
  type Book,
  type Mark,
  type Page,
  type Tool,
} from '../core/model'
import { Btn, icons, Swatches } from './common'
import { Miniature } from './Paper'

export function Pages({
  book,
  index,
  go,
  move,
  add,
  merge,
  locked,
}: {
  book: Book
  index: number
  go: (i: number) => void
  move: (from: number, to: number) => void
  add: () => void
  merge: () => void
  locked: boolean
}) {
  const list = useRef<HTMLDivElement>(null)
  const [over, setOver] = useState(-1)
  const dragging = useRef(-1)
  useEffect(() => {
    list.current?.querySelector('.current')?.scrollIntoView({ block: 'nearest' })
  }, [index, book.pages.length])
  return (
    <aside className="pages">
      <div className="aside-head">
        <h3>
          页面 <span>{book.pages.length}</span>
        </h3>
        <Btn label="插入空白页" icon={Plus} onClick={add} disabled={locked} />
      </div>
      <div className="page-list" ref={list}>
        {book.pages.map((page, i) => (
          <button
            key={page.id}
            aria-label={'第 ' + (i + 1) + ' 页'}
            aria-current={index === i ? 'page' : undefined}
            draggable={!locked}
            className={'thumbnail' + (index === i ? ' current' : '') + (over === i ? ' drop-here' : '')}
            onClick={() => go(i)}
            onDragStart={(e) => {
              dragging.current = i
              e.dataTransfer.effectAllowed = 'move'
              e.dataTransfer.setData('text/inkpage', String(i))
            }}
            onDragEnd={() => {
              dragging.current = -1
              setOver(-1)
            }}
            onDragOver={(e) => {
              if (dragging.current < 0) return
              e.preventDefault()
              setOver(i)
            }}
            onDrop={(e) => {
              if (dragging.current < 0 || locked) return
              e.preventDefault()
              e.stopPropagation()
              move(dragging.current, i)
              setOver(-1)
            }}
          >
            <Miniature page={page} source={book.sources.find((s) => s.id === page.source)} />
            <span className="page-number">{i + 1}</span>
          </button>
        ))}
      </div>
      <div className="page-footer">
        <Btn label="追加 PDF" className="outline" icon={Files} onClick={merge} disabled={locked}>
          追加 PDF
        </Btn>
      </div>
    </aside>
  )
}
export type PageAction = 'left' | 'right' | 'duplicate' | 'delete' | 'extract' | 'up' | 'down' | 'blank'
type InspectorProps = {
  page: Page
  index: number
  count: number
  tool: Tool
  mark?: Mark
  locked: boolean
  signed: boolean
  combineText: boolean
  setCombineText: (on: boolean) => void
  pageAction: (a: PageAction) => void
  select: (id?: string) => void
  color: string
  choose: (c: string) => void
  weight: number
  setWeight: (w: number) => void
  commit: (m: Mark) => void
  edit: (m: Mark) => void
  remove: () => void
  duplicate: () => void
  stack: (direction: number) => void
  restore: () => void
}
export function Inspector(props: InspectorProps) {
  const {
    page,
    index,
    count,
    tool,
    mark,
    locked,
    signed,
    combineText,
    setCombineText,
    pageAction,
    select,
    color,
    choose,
    weight,
    setWeight,
    commit,
    edit,
    remove,
    duplicate,
    stack,
    restore,
  } = props
  const { width, height } = viewSize(page)
  const kind = mark?.kind ?? tool
  const sorted = [...page.marks].reverse()
  const supportsWeight = ['rectangle', 'pen', 'arrow', 'signature'].includes(kind)
  const supportsColor = !['select', 'edit', 'image'].includes(kind)
  const Icon = icons[kind]
  const current = mark ? page.marks.indexOf(mark) : -1
  const bounds = mark && sizeAt(page, mark.turn)
  const maxWidth =
    mark && bounds ? Math.floor(Math.min(bounds.width, (bounds.height * mark.width) / mark.height)) : 0
  return (
    <aside className="inspector">
      <div className="aside-head">
        <h3>{mark ? '对象属性' : tool === 'select' ? '页面管理' : '工具选项'}</h3>
        {mark && <Btn label="取消选中" icon={X} size={15} onClick={() => select()} />}
        {!mark && tool === 'select' && (
          <span className="muted tiny">
            {index + 1} / {count}
          </span>
        )}
      </div>
      <div className="inspector-body">
        {mark || tool !== 'select' ? (
          <section>
            <div className="property-heading">
              <span>
                <Icon size={16} />
                {mark?.replaces !== undefined ? '原文替换' : kind === 'text' ? '文字' : tools[kind]}
              </span>
              {mark?.kind === 'text' && (
                <Btn label="修改文字" icon={Pencil} size={14} onClick={() => edit(mark)}>
                  编辑
                </Btn>
              )}
            </div>
            {kind === 'edit' && (
              <>
                <label className="group-text">
                  <input
                    type="checkbox"
                    checked={combineText}
                    onChange={(e) => setCombineText(e.target.checked)}
                  />
                  合并相邻文字
                </label>
                <p className="hint">
                  {combineText
                    ? '同一行中相邻的文字可一起编辑。关闭后，可单独修改每个文字片段。'
                    : '点击带边框的片段单独编辑。扫描件和转曲文字无法直接改字。'}
                </p>
              </>
            )}
            {mark?.kind === 'text' && (
              <button className="text-snippet" onClick={() => edit(mark)}>
                {mark.text}
              </button>
            )}
            {supportsColor && (
              <>
                <h4>颜色</h4>
                <Swatches
                  color={mark?.color ?? color}
                  bright={kind === 'highlight'}
                  choose={(c) => (mark ? commit({ ...mark, color: c }) : choose(c))}
                />
              </>
            )}
            {supportsWeight && (
              <>
                <h4>线宽</h4>
                <div className="stroke-widths">
                  {[1, 2, 4, 7].map((w) => (
                    <button
                      aria-label={'线宽 ' + w}
                      key={w}
                      className={(mark?.weight ?? weight) === w ? 'current' : ''}
                      onClick={() => (mark ? commit({ ...mark, weight: w }) : setWeight(w))}
                    >
                      <span style={{ height: w }} />
                    </button>
                  ))}
                </div>
              </>
            )}
            {mark && (
              <>
                <h4>尺寸</h4>
                <div className="dimension">
                  <span>{kind === 'text' ? '字号' : '宽度'}</span>
                  <input
                    aria-label="对象尺寸"
                    type="number"
                    min={kind === 'text' ? 5 : 1}
                    max={kind === 'text' ? 180 : maxWidth}
                    key={mark.width + '-' + mark.size}
                    defaultValue={Math.round((kind === 'text' ? mark.size! : mark.width) * 10) / 10}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') e.currentTarget.blur()
                    }}
                    onBlur={(e) => {
                      const n = Number(e.target.value)
                      const old = kind === 'text' ? mark.size! : mark.width
                      if (!Number.isFinite(n) || n <= 0) {
                        e.target.value = String(old)
                        return
                      }
                      if (Math.abs(n - old) < 0.051) return
                      const ratio = clamp(n / old, 0.05, maxWidth / mark.width)
                      commit(constrain(resize(mark, ratio), page))
                    }}
                  />
                  <span>pt</span>
                </div>
                <h4>层级与操作</h4>
                <div className="row controls">
                  <Btn
                    label="上移一层"
                    icon={ArrowUp}
                    disabled={current >= page.marks.length - 1}
                    onClick={() => stack(1)}
                  />
                  <Btn label="下移一层" icon={ArrowDown} disabled={current <= 0} onClick={() => stack(-1)} />
                  <Btn label="复制对象" icon={Copy} onClick={duplicate} />
                  <Btn label="删除对象" icon={Trash2} className="danger" onClick={remove} />
                </div>
              </>
            )}
          </section>
        ) : (
          <section>
            <div className="dimension-label">
              <span>
                {Math.round((width * 25.4) / 72)} × {Math.round((height * 25.4) / 72)} mm
              </span>
              <span>{page.turn}°</span>
            </div>
            <div className="page-controls">
              <Btn label="向左旋转" icon={RotateCcw} disabled={signed} onClick={() => pageAction('left')}>
                左旋
              </Btn>
              <Btn label="向右旋转" icon={RotateCw} disabled={signed} onClick={() => pageAction('right')}>
                右旋
              </Btn>
              <Btn
                label="上移页面"
                icon={ChevronUp}
                disabled={locked || index === 0}
                onClick={() => pageAction('up')}
              >
                上移
              </Btn>
              <Btn
                label="下移页面"
                icon={ChevronDown}
                disabled={locked || index === count - 1}
                onClick={() => pageAction('down')}
              >
                下移
              </Btn>
              <Btn
                label="复制页面"
                icon={ClipboardCopy}
                disabled={locked}
                onClick={() => pageAction('duplicate')}
              >
                复制
              </Btn>
              <Btn
                label="删除页面"
                icon={Trash2}
                className="danger"
                disabled={locked || count === 1}
                onClick={() => pageAction('delete')}
              >
                删除
              </Btn>
            </div>
            <Btn
              label="提取页面"
              icon={FileOutput}
              className="outline wide-btn"
              disabled={locked}
              onClick={() => pageAction('extract')}
            >
              提取页面
            </Btn>
            {locked && (
              <p className="hint">
                {signed ? '含数字签名，当前仅供阅读。' : '已保留交互表单，页面整理功能受限。'}
              </p>
            )}
          </section>
        )}
        <section className="objects">
          <h3>
            本页对象 <span>{page.marks.length}</span>
          </h3>
          {sorted.length === 0 && (
            <div className="no-objects">
              <Layers3 size={24} strokeWidth={1.45} />
              添加的文字、图片和批注
              <br />
              会显示在这里
            </div>
          )}
          {sorted.map((m) => {
            const Glyph = icons[m.kind]
            return (
              <button
                key={m.id}
                className={'layer-name' + (mark?.id === m.id ? ' current' : '')}
                onClick={() => select(m.id)}
                title={titleFor(m)}
              >
                <Glyph size={15} color={m.kind === 'image' ? undefined : m.color} />
                <span>{titleFor(m)}</span>
              </button>
            )
          })}
          {!!page.removed.length && (
            <Btn label="恢复本页原文" className="restore" icon={Undo2} size={14} onClick={restore}>
              恢复本页原文
            </Btn>
          )}
        </section>
      </div>
    </aside>
  )
}
