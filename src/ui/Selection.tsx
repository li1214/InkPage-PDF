import { TextLayer } from 'pdfjs-dist'
import { Highlighter } from 'lucide-react'
import { useLayoutEffect, useRef, useState, type PointerEvent } from 'react'
import { withPage } from '../services/preview'
import { clamp, uid, viewSize, type Source, type Page, type Mark } from '../core/model'

// A selectable text layer lives underneath movable objects. The original PDF
// data stays local even when the system copy shortcut is used.
export function Selection({
  page,
  source,
  scale,
  color,
  onHighlight,
  onClear,
}: {
  page: Page
  source: Source
  scale: number
  color: string
  onHighlight?: (marks: Mark[]) => void
  onClear: () => void
}) {
  const target = useRef<HTMLDivElement>(null)
  const [bubble, setBubble] = useState<{ x: number; y: number; marks: Mark[] }>()
  const anchor = useRef<{ id: number; caret: CaretPosition; x: number; y: number } | null>(null)
  const removed = page.removed.join(',')
  useLayoutEffect(() => {
    const root = target.current!
    let cancelled = false,
      layer: TextLayer | undefined
    const content = document.createElement('div')
    content.className = 'select-text'
    content.style.setProperty('--total-scale-factor', String(scale))
    root.replaceChildren(content)
    setBubble(undefined)
    void withPage(source, page, async (pdf) => {
      if (cancelled) return
      layer = new TextLayer({
        textContentSource: pdf.streamTextContent(),
        container: content,
        viewport: pdf.getViewport({ scale: scale / pdf.userUnit, rotation: page.turn }),
      })
      await layer.render()
    }).catch(() => {
      if (!cancelled) content.replaceChildren()
    })
    function selected() {
      const selection = window.getSelection()
      if (
        !selection ||
        selection.isCollapsed ||
        !root.contains(selection.anchorNode) ||
        !root.contains(selection.focusNode)
      )
        setBubble(undefined)
    }
    document.addEventListener('selectionchange', selected)
    return () => {
      cancelled = true
      layer?.cancel()
      document.removeEventListener('selectionchange', selected)
    }
  }, [page.id, page.turn, removed, source, scale])
  function caretAt(e: PointerEvent) {
    const caret = document.caretPositionFromPoint(e.clientX, e.clientY)
    return caret && caret.offsetNode.nodeType === Node.TEXT_NODE && target.current?.contains(caret.offsetNode)
      ? caret
      : null
  }
  function finish(e: PointerEvent) {
    const selection = window.getSelection()
    // Chromium may stop extending the native selection on the first frame after
    // a PDF font loads. Resolve the actual drag endpoints, including reverse drags.
    const first = anchor.current
    anchor.current = null
    if (first && first.id === e.pointerId && Math.hypot(e.clientX - first.x, e.clientY - first.y) >= 4) {
      const end = caretAt(e)
      if (end && target.current?.contains(first.caret.offsetNode)) {
        selection?.setBaseAndExtent(first.caret.offsetNode, first.caret.offset, end.offsetNode, end.offset)
      }
    }
    if (!onHighlight || !selection?.rangeCount || selection.isCollapsed || !selection.toString().trim())
      return
    const root = target.current!
    if (!root.contains(selection.anchorNode) || !root.contains(selection.focusNode)) return
    const area = root.getBoundingClientRect()
    const { width, height } = viewSize(page)
    const marks: Mark[] = []
    for (const rect of selection.getRangeAt(0).getClientRects()) {
      if (rect.width < 1 || rect.height < 1) continue
      const x = clamp((rect.left - area.left) / scale, 0, width)
      const y = clamp((rect.top - area.top) / scale, 0, height)
      const w = Math.min(rect.width / scale, width - x),
        h = Math.min(rect.height / scale, height - y)
      if (
        w < 0.1 ||
        h < 0.1 ||
        marks.some((m) => Math.abs(x - m.x) < 0.5 && Math.abs(y - m.y) < 0.5 && Math.abs(w - m.width) < 1)
      )
        continue
      marks.push({
        kind: 'highlight',
        id: uid(),
        color,
        weight: 1,
        x,
        y,
        width: w,
        height: h,
        turn: page.turn,
      })
      if (marks.length > 500) return
    }
    if (marks.length)
      setBubble({
        x: clamp(marks[0].x * scale, 5, area.width - 110),
        y: Math.max(5, marks[0].y * scale - 38),
        marks,
      })
  }
  return (
    <>
      <div
        className="selection"
        ref={target}
        onPointerDown={(e) => {
          const caret = e.button === 0 && !e.shiftKey && e.pointerType === 'mouse' ? caretAt(e) : null
          anchor.current = caret ? { id: e.pointerId, caret, x: e.clientX, y: e.clientY } : null
          setBubble(undefined)
          onClear()
        }}
        onPointerCancel={() => {
          anchor.current = null
        }}
        onPointerUp={finish}
      />
      {bubble && onHighlight && (
        <button
          aria-label="高亮选区"
          className="selection-action"
          style={{ left: bubble.x, top: bubble.y }}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => {
            onHighlight(bubble.marks)
            window.getSelection()?.removeAllRanges()
            setBubble(undefined)
          }}
        >
          <Highlighter size={14} />
          高亮选区
        </button>
      )}
    </>
  )
}
