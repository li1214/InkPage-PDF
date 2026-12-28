import { useEffect, useState } from 'react'
import { ChevronUp, ChevronDown, Search, X } from 'lucide-react'
import type { Book } from '../core/model'
import { matchPage, type Hit } from '../services/preview'
import { Btn } from './common'
export function FindBar({ book, show, close }: { book: Book; show: (hit?: Hit) => void; close: () => void }) {
  const [input, setInput] = useState('')
  const [hits, setHits] = useState<Hit[]>([])
  const [index, setIndex] = useState(0)
  const [status, setStatus] = useState('')
  useEffect(() => {
    let cancelled = false
    setHits([])
    setIndex(0)
    show()
    const text = input.trim()
    if (!text) {
      setStatus('')
      return
    }
    setStatus('查找中')
    const timer = setTimeout(async () => {
      try {
        const results: Hit[] = []
        for (const page of book.pages) {
          const source = book.sources.find((s) => s.id === page.source)
          const next = await matchPage(page, source, text)
          if (cancelled) return
          results.push(...next)
          if (results.length >= 5000) break
        }
        if (cancelled) return
        setHits(results)
        setStatus(results.length ? '' : '无结果')
        show(results[0])
      } catch {
        if (!cancelled) setStatus('查找失败')
      }
    }, 220)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [input, book])
  function step(inc: number) {
    if (!hits.length) return
    const pos = (index + inc + hits.length) % hits.length
    setIndex(pos)
    show(hits[pos])
  }
  return (
    <div className="findbar">
      <Search size={16} />
      <input
        autoFocus
        type="search"
        aria-label="查找文档文字"
        placeholder="查找文档文字"
        value={input}
        onChange={(e) => setInput(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.nativeEvent.isComposing) step(e.shiftKey ? -1 : 1)
          if (e.key === 'Escape') {
            e.preventDefault()
            close()
          }
        }}
      />
      <span>{status || (hits.length ? index + 1 + ' / ' + hits.length : '')}</span>
      <Btn label="上一个匹配" icon={ChevronUp} onClick={() => step(-1)} disabled={!hits.length} />
      <Btn label="下一个匹配" icon={ChevronDown} onClick={() => step(1)} disabled={!hits.length} />
      <Btn label="关闭查找" icon={X} onClick={close} />
    </div>
  )
}
