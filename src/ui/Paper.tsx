// The canvas renderer derives from ShizukuIchi/pdf-editor src/PDFPage.svelte.
// Copyright (c) 2020 ShizukuIchi. See licenses/ShizukuIchi-pdf-editor.txt.
import {
  memo,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type PointerEvent,
} from 'react'
import type { RenderTask } from 'pdfjs-dist'
import { LoaderCircle, FileWarning } from 'lucide-react'
import { withPage, type Hit } from '../services/preview'
import { task } from '../services/engine'
import { Selection } from './Selection'
import { editableRuns } from '../core/textRuns'
import { arrow, normalizeInk, pathD } from '../core/ink'
import {
  changeFrame,
  clamp,
  constrain,
  resize,
  sizeAt,
  svgFrame,
  uid,
  viewSize,
  type Page,
  type Source,
  type Mark,
  type Tool,
  type Point,
  type TextRun,
} from '../core/model'

export const Background = memo(function Background({
  page,
  source,
  scale,
  thumb = false,
}: {
  page: Page
  source?: Source
  scale: number
  thumb?: boolean
}) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [state, setState] = useState('loading')
  const version = page.removed.join(',')
  useEffect(() => {
    if (!source) {
      setState('ready')
      return
    }
    let cancelled = false,
      render: RenderTask | undefined
    const c = canvas.current!
    setState('loading')
    void withPage(source, page, async (pdf) => {
      if (cancelled) return
      const { width, height } = viewSize(page)
      const ratio = Math.min(
        scale * Math.max(thumb ? 1.6 : 1.5, devicePixelRatio),
        Math.sqrt((thumb ? 500000 : 18000000) / (width * height)),
        10000 / Math.max(width, height),
      )
      const viewport = pdf.getViewport({ scale: ratio / pdf.userUnit, rotation: page.turn })
      const buffer = document.createElement('canvas')
      buffer.width = Math.max(1, Math.ceil(viewport.width))
      buffer.height = Math.max(1, Math.ceil(viewport.height))
      render = pdf.render({ canvas: buffer, viewport, background: '#ffffff' })
      await render.promise
      if (cancelled) return
      c.width = buffer.width
      c.height = buffer.height
      c.getContext('2d', { alpha: false })!.drawImage(buffer, 0, 0)
      buffer.width = 0
      buffer.height = 0
      setState('ready')
    }).catch((err) => {
      if (!cancelled) {
        setState('error')
        console.error('页面渲染失败', err)
      }
    })
    return () => {
      cancelled = true
      render?.cancel()
    }
  }, [source, page.index, page.turn, version, scale, thumb])
  return (
    <>
      {source && <canvas ref={canvas} className="pdf-raster" data-render={state} />}
      {source && state === 'loading' && (
        <div className="paper-loading">
          <LoaderCircle size={19} className="spin" />
        </div>
      )}
      {source && state === 'error' && (
        <div className="paper-failure">
          <FileWarning />
          {!thumb && '此页无法显示，请检查 PDF 文件。'}
        </div>
      )}
    </>
  )
})
export function Shape({ mark: m }: { mark: Mark }) {
  const { width, height, weight, color } = m
  switch (m.kind) {
    case 'text':
      return (
        <text
          fill={color}
          fontFamily="InkText"
          fontSize={m.size}
          stroke={m.bold ? color : 'none'}
          strokeWidth={m.size! * 0.032}
          xmlSpace="preserve"
          style={{ whiteSpace: 'pre', fontKerning: 'none', fontVariantLigatures: 'none' }}
        >
          {m.text!.split('\n').map((line, i) => (
            <tspan x={0} y={m.size! * (1 + i * 1.35)} key={i}>
              {line}
            </tspan>
          ))}
        </text>
      )
    case 'image':
      return <image width={width} height={height} href={m.image} preserveAspectRatio="none" />
    case 'highlight':
      return (
        <rect
          width={width}
          height={height}
          fill={color}
          opacity={0.48}
          style={{ mixBlendMode: 'multiply' }}
        />
      )
    case 'rectangle':
      return <rect width={width} height={height} fill="none" strokeWidth={weight} stroke={color} />
    default:
      return (
        <path
          d={pathD(m.strokes!)}
          fill="none"
          stroke={color}
          strokeWidth={weight}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      )
  }
}
function Layer({ page, mark: m, children }: { page: Page; mark: Mark; children?: ReactNode }) {
  return (
    <g transform={svgFrame(page, m.turn)}>
      <g transform={'translate(' + m.x + ' ' + m.y + ')'}>
        <Shape mark={m} />
        {children}
      </g>
    </g>
  )
}
export function Miniature({ page, source }: { page: Page; source?: Source }) {
  const { width, height } = viewSize(page)
  const factor = Math.min(114 / width, 151 / height)
  const ref = useRef<HTMLDivElement>(null)
  const [visible, setVisible] = useState(false)
  useEffect(() => {
    const watcher = new IntersectionObserver(([e]) => setVisible(e.isIntersecting), { rootMargin: '300px' })
    watcher.observe(ref.current!)
    return () => watcher.disconnect()
  }, [])
  return (
    <div ref={ref} className="miniature" style={{ width: width * factor, height: height * factor }}>
      {visible && (
        <>
          <Background page={page} source={source} scale={factor} thumb />
          <svg viewBox={'0 0 ' + width + ' ' + height}>
            {page.marks.map((m) => (
              <Layer key={m.id} page={page} mark={m} />
            ))}
          </svg>
        </>
      )}
    </div>
  )
}

type Drag =
  { type: 'move' | 'scale'; origin: Point; mark: Mark } | { type: 'draw'; points: Point[]; id: string }
export type SurfaceProps = {
  page: Page
  source?: Source
  tool: Tool
  selected?: string
  scale: number
  color: string
  weight: number
  onSelect: (id?: string) => void
  combineText: boolean
  onText: (m: Mark, indexes?: number[]) => void
  onCommit: (m: Mark) => void
  onAdd: (m: Mark) => void
  hit?: Hit
  highlightColor: string
  highlight?: (marks: Mark[]) => void
}
export function Paper({
  page,
  source,
  tool,
  selected,
  scale,
  color,
  weight,
  onSelect,
  onText,
  combineText,
  onCommit,
  onAdd,
  hit,
  highlight,
  highlightColor,
}: SurfaceProps) {
  const { width, height } = viewSize(page)
  const drag = useRef<Drag | null>(null)
  const overlay = useRef<SVGSVGElement>(null)
  const [draft, setDraft] = useState<Mark>()
  const [runs, setRuns] = useState<TextRun[]>()
  const [error, setError] = useState(false)
  const editing = tool === 'edit'
  useEffect(() => {
    if (!editing) return
    let stopped = false
    setError(false)
    setRuns(undefined)
    if (!source) {
      setRuns([])
      return
    }
    const { index, width, height, left, bottom } = page
    void task('inspect', { data: source.data, page: { index, width, height, left, bottom } })
      .then((r) => {
        if (!stopped) setRuns(r)
      })
      .catch(() => {
        if (!stopped) setError(true)
      })
    return () => {
      stopped = true
    }
  }, [source, page.index, editing])
  useLayoutEffect(() => {
    drag.current = null
    setDraft(undefined)
  }, [page.id, page.turn, tool])
  // Losing pointer capture alone is not a cancellation. A native window can
  // transfer capture while mouse events continue to arrive on the paper.
  useEffect(() => {
    function cancel() {
      drag.current = null
      setDraft(undefined)
    }
    function outside(event: globalThis.PointerEvent) {
      if (event.isPrimary && drag.current && !overlay.current?.contains(event.target as Node)) cancel()
    }
    window.addEventListener('blur', cancel)
    window.addEventListener('pointerup', outside)
    window.addEventListener('pointerdown', outside)
    return () => {
      window.removeEventListener('blur', cancel)
      window.removeEventListener('pointerup', outside)
      window.removeEventListener('pointerdown', outside)
    }
  }, [])
  const available = useMemo(
    () => runs && editableRuns(runs, page.removed, combineText),
    [runs, page.removed, combineText],
  )
  function point(e: PointerEvent<SVGSVGElement>) {
    const r = e.currentTarget.getBoundingClientRect()
    return {
      x: clamp(((e.clientX - r.left) * width) / r.width, 0, width),
      y: clamp(((e.clientY - r.top) * height) / r.height, 0, height),
    }
  }
  function start(e: PointerEvent<SVGSVGElement>) {
    if (e.button !== 0 || !e.isPrimary) return
    drag.current = null
    setDraft(undefined)
    const p = point(e)
    const target = e.target as SVGElement
    if (editing) {
      const run = available?.find((r) => String(r.index) === target.dataset.original)
      if (run) {
        onText(
          {
            id: uid(),
            kind: 'text',
            color: run.color,
            turn: run.turn,
            weight: 2,
            x: run.x,
            y: run.y,
            width: run.width,
            height: run.height,
            size: run.size,
            text: run.text,
            bold: run.bold,
            replaces: run.index,
          },
          run.indexes,
        )
      }
      return
    }
    if (tool === 'select') {
      const m = page.marks.find((obj) => obj.id === target.dataset.mark)
      onSelect(m?.id)
      if (!m) return
      drag.current = {
        type: target.dataset.resize ? 'scale' : 'move',
        origin: changeFrame(p, page, page.turn, m.turn),
        mark: m,
      }
    } else if (tool === 'text') {
      onText({
        id: uid(),
        kind: 'text',
        color,
        turn: page.turn,
        weight: 2,
        x: p.x,
        y: p.y - 13,
        width: 0,
        height: 21,
        size: 16,
        text: '',
      })
      return
    } else if (['pen', 'rectangle', 'arrow', 'highlight'].includes(tool)) {
      onSelect()
      drag.current = { type: 'draw', points: [p], id: uid() }
    } else return
    // Keep clicks on the hit rectangle. Capturing on the parent SVG would
    // retarget dblclick and make inline text re-editing unreachable.
    const capture = target.dataset.mark ? target : e.currentTarget
    capture.setPointerCapture(e.pointerId)
  }
  function next(e: PointerEvent<SVGSVGElement>) {
    const active = drag.current
    if (!active) return
    const p = point(e)
    if (active.type !== 'draw') {
      const m = active.mark
      const current = changeFrame(p, page, page.turn, m.turn)
      const dx = current.x - active.origin.x,
        dy = current.y - active.origin.y
      if (Math.hypot(dx, dy) < 0.1) return m
      if (active.type === 'move') return constrain({ ...m, x: m.x + dx, y: m.y + dy }, page)
      const view = sizeAt(page, m.turn)
      const factor = clamp(
        1 + (dx * m.width + dy * m.height) / (m.width ** 2 + m.height ** 2),
        0.08,
        Math.min((view.width - m.x) / m.width, (view.height - m.y) / m.height),
      )
      return resize(m, factor)
    }
    const first = active.points[0]
    const base = { id: active.id, color, weight, turn: page.turn }
    if (tool === 'pen') {
      const last = active.points.at(-1)!
      if (Math.hypot(p.x - last.x, p.y - last.y) > 0.35) active.points.push(p)
      return { ...base, kind: tool, ...normalizeInk([active.points], weight / 2 + 1) } as Mark
    }
    if (tool === 'arrow')
      return { ...base, kind: tool, ...normalizeInk(arrow(first, p, weight), weight / 2 + 1) } as Mark
    if (tool === 'rectangle' || tool === 'highlight')
      return {
        ...base,
        kind: tool,
        x: Math.min(first.x, p.x),
        y: Math.min(first.y, p.y),
        width: Math.abs(first.x - p.x),
        height: Math.abs(first.y - p.y),
      } as Mark
  }
  function finish(e: PointerEvent<SVGSVGElement>) {
    if (!drag.current || !e.isPrimary) return
    const before = drag.current
    const m = next(e)
    drag.current = null
    setDraft(undefined)
    if (!m) return
    if (before.type === 'draw') {
      if ((m.kind === 'rectangle' || m.kind === 'highlight') && (m.width < 2 || m.height < 2)) return
      if (m.kind === 'arrow' && m.width + m.height < 10) return
      onAdd(m)
    } else if (m !== before.mark) onCommit(m)
  }
  useEffect(() => {
    if (!hit) return
    const target = overlay.current?.querySelector('.find-hit')
    if (target) target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }, [hit, scale])
  const outline = 1.5 / scale
  const handle = 10 / scale
  return (
    <div
      className="paper"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onSelect()
      }}
      style={{ width: width * scale, height: height * scale }}
      data-testid="paper"
    >
      <Background page={page} source={source} scale={scale} />
      {tool === 'select' && source && (
        <Selection
          source={source}
          page={page}
          scale={scale}
          color={highlightColor}
          onClear={() => onSelect()}
          onHighlight={highlight}
        />
      )}
      <svg
        className={'edit-layer tool-' + tool}
        viewBox={'0 0 ' + width + ' ' + height}
        ref={overlay}
        onPointerDown={start}
        onPointerMove={(e) => {
          if (drag.current && e.isPrimary && e.buttons & 1) setDraft(next(e))
        }}
        onPointerUp={finish}
        onPointerCancel={() => {
          drag.current = null
          setDraft(undefined)
        }}
        onDoubleClick={(e) => {
          const m = page.marks.find((x) => x.id === (e.target as SVGElement).dataset.mark)
          if (m?.kind === 'text' && tool === 'select') onText(m)
        }}
      >
        {hit && (
          <g transform={svgFrame(page, hit.turn)}>
            <rect
              className="find-hit"
              x={hit.x - 1}
              y={hit.y - 1}
              width={hit.width + 2}
              height={hit.height + 2}
            />
          </g>
        )}
        {page.marks.map((item) => {
          const m = draft?.id === item.id ? draft : item
          const active = m.id === selected && tool === 'select'
          return (
            <Layer page={page} mark={m} key={m.id}>
              {tool === 'select' && (
                <>
                  <rect
                    className={'object-box' + (active ? ' is-selected' : '')}
                    data-mark={m.id}
                    x={-outline}
                    y={-outline}
                    width={m.width + 2 * outline}
                    height={m.height + 2 * outline}
                    strokeWidth={outline}
                  />
                  {active && (
                    <rect
                      data-mark={m.id}
                      data-resize="true"
                      className="resize-handle"
                      x={m.width - handle / 2}
                      y={m.height - handle / 2}
                      width={handle}
                      height={handle}
                      rx={2 / scale}
                      strokeWidth={outline}
                    />
                  )}
                </>
              )}
            </Layer>
          )
        })}
        {draft && drag.current?.type === 'draw' && <Layer page={page} mark={draft} />}
        {editing &&
          available?.map((r) => (
            <g key={r.index} transform={svgFrame(page, r.turn)}>
              <rect
                data-original={r.index}
                data-fragments={r.indexes.length}
                aria-label={r.text}
                className="original-box"
                x={r.x - 1}
                y={r.y}
                width={r.width + 2}
                height={r.height}
                strokeWidth={1 / scale}
                rx={2 / scale}
              >
                <title>{r.text}</title>
              </rect>
            </g>
          ))}
      </svg>
      {editing && !available?.length && (
        <div className="empty-runs">
          {error
            ? '无法识别当前页文字'
            : !available
              ? '正在定位原文…'
              : '本页没有可直接修改的原文，可使用「添加文字」'}
        </div>
      )}
    </div>
  )
}
