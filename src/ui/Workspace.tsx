import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ChevronLeft, ChevronRight, Minus, Plus, Maximize, MoveHorizontal } from 'lucide-react'
import { clamp, viewSize, type Tool } from '../core/model'
import { Btn, Divider } from './common'
import { Paper, type SurfaceProps } from './Paper'
export type Zoom = 'fit' | 'width' | number
export const hints: Record<Tool, string> = {
  select: '拖选原文可复制或高亮，双击新增文字可修改',
  edit: '点击带边框的原文进行修改或删除',
  text: '点击页面，放置一段文字',
  image: '插入 PNG 或 JPEG 图片',
  signature: '手写签名可自由移动和缩放',
  pen: '按住鼠标在页面上书写',
  highlight: '拖动框选要高亮的区域',
  rectangle: '在页面上拖动绘制矩形',
  arrow: '从起点拖动到箭头位置',
}
type Props = Omit<SurfaceProps, 'scale'> & {
  zoom: Zoom
  setZoom: (value: Zoom) => void
  onScale: (scale: number) => void
  index: number
  count: number
  go: (n: number) => void
  status?: string
}
export const zoomValue = (scale: number, inc: number) =>
  clamp(Math.round(scale * (inc > 0 ? 1.2 : 1 / 1.2) * 100) / 100, 0.1, 5)
export function Workspace({ zoom, setZoom, onScale, index, count, go, status, ...paper }: Props) {
  const stage = useRef<HTMLDivElement>(null)
  const [area, setArea] = useState({ w: 1, h: 1 })
  const [number, setNumber] = useState(String(index + 1))
  const { page } = paper
  const size = viewSize(page)
  const width = Math.max(80, area.w - 64) / size.width
  const fit = Math.min(width, Math.max(80, area.h - 52) / size.height)
  const scale = typeof zoom === 'number' ? zoom : Math.min(zoom === 'width' ? width : fit, 4)
  useLayoutEffect(() => {
    const el = stage.current!
    function measure() {
      setArea({ w: el.clientWidth, h: el.clientHeight })
    }
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    measure()
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    onScale(scale)
  }, [scale])
  useEffect(() => {
    setNumber(String(index + 1))
  }, [index])
  useLayoutEffect(() => {
    stage.current!.scrollTop = 0
    stage.current!.scrollLeft = (stage.current!.scrollWidth - stage.current!.clientWidth) / 2
  }, [page.id, page.turn])
  useEffect(() => {
    const el = stage.current!
    const change = (e: WheelEvent) => {
      if (!e.metaKey && !e.ctrlKey) return
      e.preventDefault()
      if (e.deltaY) setZoom(clamp(scale * Math.exp(-e.deltaY * 0.003), 0.1, 5))
    }
    el.addEventListener('wheel', change, { passive: false })
    return () => el.removeEventListener('wheel', change)
  }, [scale])
  return (
    <main className="workspace">
      <div
        className="stage"
        ref={stage}
        onPointerDown={(e) => {
          if (e.target === e.currentTarget) paper.onSelect()
        }}
      >
        {area.w > 1 && <Paper key={page.id} {...paper} scale={scale} />}
      </div>
      <div className="statusbar">
        <div className="row pager">
          <Btn
            label="上一页"
            icon={ChevronLeft}
            size={16}
            disabled={index <= 0}
            onClick={() => go(index - 1)}
          />
          <input
            aria-label="跳至页码"
            value={number}
            inputMode="numeric"
            onFocus={(e) => e.target.select()}
            onChange={(e) => setNumber(e.target.value)}
            onBlur={() => {
              const i = Number(number)
              setNumber(String(index + 1))
              if (Number.isInteger(i) && i >= 1 && i <= count) go(i - 1)
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') e.currentTarget.blur()
            }}
          />
          <span>/ {count}</span>
          <Btn
            label="下一页"
            icon={ChevronRight}
            size={16}
            disabled={index >= count - 1}
            onClick={() => go(index + 1)}
          />
        </div>
        <div className="usage">{status || hints[paper.tool]}</div>
        <div className="row zoom">
          <Btn
            label="缩小"
            icon={Minus}
            size={15}
            disabled={scale <= 0.1}
            onClick={() => setZoom(zoomValue(scale, -1))}
          />
          <button className="percent" onClick={() => setZoom(1)} title="实际大小">
            {Math.round(scale * 100)}%
          </button>
          <Btn
            label="放大"
            icon={Plus}
            size={15}
            disabled={scale >= 5}
            onClick={() => setZoom(zoomValue(scale, 1))}
          />
          <Divider />
          <Btn
            label="适合宽度"
            icon={MoveHorizontal}
            size={16}
            active={zoom === 'width'}
            onClick={() => setZoom('width')}
          />
          <Btn
            label="适合页面"
            icon={Maximize}
            size={15}
            active={zoom === 'fit'}
            onClick={() => setZoom('fit')}
          />
        </div>
      </div>
    </main>
  )
}
