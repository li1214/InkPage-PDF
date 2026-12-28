import { Fragment, useEffect, useReducer, useRef, useState } from 'react'
import {
  ChevronDown,
  Download,
  FileDown,
  FolderOpen,
  Home,
  Keyboard,
  PanelLeft,
  PanelRight,
  Printer,
  Redo2,
  Save,
  Search,
  Undo2,
} from 'lucide-react'
import {
  blankPage,
  clonePage,
  constrain,
  highlighters,
  movePage,
  orientation,
  palette,
  tools,
  uid,
  updatePage,
  viewSize,
  type Point,
  type Book,
  type Mark,
  type Tool,
} from '../core/model'
import { begin, transact } from '../core/history'
import { joinBooks, guardBook } from '../core/document'
import { dropPoint, imageAccept, imageMark, isImageFile } from '../services/image'
import { task } from '../services/engine'
import type { Hit } from '../services/preview'
import { Btn, cmd, Divider, icons, shift } from './common'
import { FindBar } from './FindBar'
import { RangeDialog, SignatureDialog, TextDialog } from './dialogs'
import { Inspector, Pages, type PageAction } from './Sidebars'
import { Workspace, zoomValue, type Zoom } from './Workspace'

export type Work = (label: string, fn: () => Promise<void>) => Promise<void>
type Props = {
  initial: Book
  modified: boolean
  work: Work
  setDirty: (d: boolean) => void
  notice: (message: string) => void
  home: () => void
  open: () => void
  help: () => void
  blocked: boolean
}
const allTools: Tool[] = [
  'select',
  'edit',
  'text',
  'image',
  'signature',
  'highlight',
  'pen',
  'rectangle',
  'arrow',
]
const shortcuts: Partial<Record<Tool, string>> = {
  select: 'V',
  edit: 'E',
  text: 'T',
  pen: 'P',
  highlight: 'H',
  rectangle: 'R',
  arrow: 'A',
}
type Dialog = { kind: 'text'; mark: Mark; indexes?: number[] } | { kind: 'signature' | 'range' }
export function Editor({ initial, modified, work, setDirty, notice, home, open, help, blocked }: Props) {
  const [history, dispatch] = useReducer(transact, initial, begin)
  const { book, page: id } = history.now
  const index = book.pages.findIndex((p) => p.id === id)
  const page = book.pages[index]
  const source = book.sources.find((s) => s.id === page.source)
  const signed = book.sources.some((s) => s.signed)
  const locked = signed || book.sources.some((s) => s.form)
  const [saved, setSaved] = useState<Book | null>(modified ? null : initial)
  const dirty = book !== saved
  const [tool, setTool] = useState<Tool>('select')
  const [combineText, setCombineText] = useState(true)
  const [selected, setSelected] = useState<string>()
  const mark = page.marks.find((m) => m.id === selected)
  const [colors, setColors] = useState<Record<string, string>>({
    highlight: highlighters[0],
    text: palette[0],
  })
  const color = colors[tool] || palette[4]
  const [weight, setWeight] = useState(2)
  const [zoom, setZoom] = useState<Zoom>('fit')
  const scale = useRef(1)
  const [left, setLeft] = useState(true)
  const [right, setRight] = useState(true)
  const [dialog, setDialog] = useState<Dialog>()
  const [find, setFind] = useState(false)
  const [hit, setHit] = useState<Hit>()
  const [menu, setMenu] = useState(false)
  const popover = useRef<HTMLDivElement>(null)
  const image = useRef<HTMLInputElement>(null)
  const base = book.name.replace(/\.(pdf|inkpage)$/i, '')
  useEffect(() => {
    setDirty(dirty)
  }, [dirty, setDirty])
  useEffect(() => {
    document.title = book.name + ' — InkPage PDF'
  }, [book.name])
  useEffect(() => {
    if (!menu) return
    const dismiss = (e: PointerEvent) => {
      if (!popover.current?.contains(e.target as Node)) setMenu(false)
    }
    window.addEventListener('pointerdown', dismiss)
    return () => window.removeEventListener('pointerdown', dismiss)
  }, [menu])
  function change(next: Book, pageId = id) {
    if (signed) return
    guardBook(next)
    dispatch({ type: 'change', state: { book: next, page: pageId } })
  }
  function select(next?: string) {
    setSelected(next)
    if (next) setTool('select')
  }
  function go(n: number) {
    if (!book.pages[n] || n === index) return
    dispatch({ type: 'nav', id: book.pages[n].id })
    setSelected(undefined)
  }
  function move(from: number, to: number) {
    if (locked || !book.pages[from]) return
    change(movePage(book, from, to), book.pages[from].id)
    setSelected(undefined)
  }
  function travel(type: 'undo' | 'redo') {
    dispatch({ type })
    setSelected(undefined)
    setTool('select')
  }
  function commit(m: Mark) {
    change(updatePage(book, id, { marks: page.marks.map((obj) => (obj.id === m.id ? m : obj)) }))
  }
  function add(m: Mark, indexes?: number[]) {
    // Store every original object on the page. The replacement keeps the first
    // index as its identity, preserving compatibility with existing projects.
    const removed =
      m.replaces === undefined ? page.removed : [...new Set([...page.removed, ...(indexes ?? [m.replaces])])]
    change(updatePage(book, id, { marks: [...page.marks, m], removed }))
    select(m.id)
    setDialog(undefined)
  }
  function remove() {
    if (!mark) return
    change(updatePage(book, id, { marks: page.marks.filter((m) => m.id !== mark.id) }))
    setSelected(undefined)
  }
  function duplicate() {
    if (mark)
      add(constrain({ ...mark, id: uid(), x: mark.x + 14, y: mark.y + 14, replaces: undefined }, page))
  }
  function stack(delta: number) {
    const marks = [...page.marks]
    const n = marks.findIndex((m) => m.id === selected)
    if (n < 0 || !marks[n + delta]) return
    marks.splice(n + delta, 0, marks.splice(n, 1)[0])
    change(updatePage(book, id, { marks }))
  }
  function restore() {
    change(updatePage(book, id, { marks: page.marks.filter((m) => m.replaces === undefined), removed: [] }))
    select()
    setTool('select')
  }
  function action(a: PageAction) {
    if (signed) return
    if (a === 'left' || a === 'right') {
      change(updatePage(book, id, { turn: orientation(page.turn + (a === 'left' ? -90 : 90)) }))
      return
    }
    if (locked) return
    if (a === 'extract') {
      setMenu(false)
      setDialog({ kind: 'range' })
      return
    }
    select()
    setTool('select')
    if (a === 'up' || a === 'down') {
      move(index, index + (a === 'up' ? -1 : 1))
      return
    }
    const pages = [...book.pages]
    if (a === 'delete') {
      if (pages.length === 1) return
      pages.splice(index, 1)
      change({ ...book, pages }, pages[Math.min(index, pages.length - 1)].id)
    } else {
      if (pages.length >= 2000) {
        notice('最多支持 2000 页')
        return
      }
      const next = a === 'blank' ? blankPage() : clonePage(page)
      pages.splice(index + 1, 0, next)
      change({ ...book, pages }, next.id)
    }
  }
  function merge() {
    if (locked) return
    void work('正在追加文档', async () => {
      const files = await window.ink.pick(true)
      if (!files.length) return
      const second = await task('open', files)
      change(joinBooks([book, second]), second.pages[0].id)
      setSelected(undefined)
      setTool('select')
      notice('已追加 ' + second.pages.length + ' 页')
    })
  }
  function save(kind: 'project' | 'pdf', indices?: number[]) {
    setMenu(false)
    setDialog(undefined)
    if (signed) return
    void work(kind === 'pdf' ? '正在生成 PDF' : '正在保存工程', async () => {
      const output = indices ? { ...book, pages: indices.map((n) => book.pages[n]) } : book
      const bytes = await task(kind === 'pdf' ? 'export' : 'project', output)
      const name = base + (kind === 'project' ? '' : indices ? '-提取页' : '-已编辑')
      const file = await window.ink.save(kind, name, bytes)
      if (!file) return
      if (!indices) setSaved(book)
      notice((kind === 'project' ? '已保存工程 · ' : '已导出 · ') + file)
    })
  }
  function printDocument() {
    if (blocked || dialog) return
    setMenu(false)
    void work('正在准备打印', async () => {
      const data = await task('print', book)
      const result = await window.ink.print(base, data)
      // Printing is independent of saving. Keep the history and dirty flag intact.
      notice(result === 'submitted' ? '已提交打印任务' : '已取消打印')
    })
  }
  function insertImages(files: File[], point?: Point) {
    if (signed) return notice('文档受数字签名保护，仅供阅读，无法插入图片。')
    if (!files.length || blocked || dialog) return
    if (!files.every(isImageFile)) return notice('请将图片与 PDF 或工程文件分开拖入。')
    void work('正在插入图片', async () => {
      if (files.length > 100 || files.reduce((sum, f) => sum + f.size, 0) > 128 * 1024 * 1024)
        throw new Error('一次最多插入 100 张图片，总大小不超过 128 MB。')
      const images: Mark[] = []
      const view = viewSize(page)
      const start = point ?? { x: view.width / 2, y: view.height / 2 }
      // Decode sequentially, then commit the entire drop as one undoable edit.
      // Stagger towards the page interior so several pictures can be selected.
      const step = Math.min(14, (Math.min(view.width, view.height) * 0.25) / Math.max(1, files.length - 1))
      let bytes = 0
      for (const file of files) {
        const mark = await imageMark(file, page, start)
        // Offset only after fitting the first position to the page. Otherwise
        // equally sized files dropped at a corner all snap to the same point.
        const offset = images.length * step
        mark.x += start.x > view.width / 2 ? -offset : offset
        mark.y += start.y > view.height / 2 ? -offset : offset
        bytes += mark.image!.length
        if (bytes > 128 * 1024 * 1024) throw new Error('图片合计过大，请分批插入。')
        images.push(constrain(mark, page))
      }
      change(updatePage(book, id, { marks: [...page.marks, ...images] }))
      select(images.at(-1)!.id)
    })
  }
  function chooseTool(next: Tool) {
    if (signed && next !== 'select') return
    if (next === 'image') {
      image.current?.click()
      return
    }
    if (next === 'signature') {
      setDialog({ kind: 'signature' })
      return
    }
    setTool(next)
    select()
  }
  function closeFind() {
    setFind(false)
    setHit(undefined)
  }
  function edit(m: Mark, indexes?: number[]) {
    if (!signed) setDialog({ kind: 'text', mark: m, indexes })
  }
  useEffect(() =>
    window.ink.listen((command) => {
      if ((command === 'undo' || command === 'redo') && document.activeElement?.matches('textarea,input')) {
        document.execCommand(command)
        return
      }
      if (blocked || dialog || document.querySelector('dialog[open]')) return
      switch (command) {
        case 'merge':
          merge()
          break
        case 'find':
          setFind(true)
          document.querySelector<HTMLInputElement>('.findbar input')?.focus()
          break
        case 'fit':
          setZoom('fit')
          break
        case 'zoomIn':
        case 'zoomOut':
          setZoom(zoomValue(scale.current, command === 'zoomIn' ? 1 : -1))
          break
        case 'save':
          save('project')
          break
        case 'export':
          save('pdf')
          break
        case 'print':
          printDocument()
          break
        case 'undo':
        case 'redo':
          travel(command)
          break
      }
    }),
  )
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (blocked || dialog || document.querySelector('dialog[open]') || e.isComposing || e.defaultPrevented)
        return
      const key = e.key.toLowerCase()
      if (
        key === 'p' &&
        (window.ink.platform === 'darwin' ? e.metaKey : e.ctrlKey) &&
        !e.altKey &&
        !e.shiftKey
      ) {
        e.preventDefault()
        if (!e.repeat) printDocument()
        return
      }
      if (e.target instanceof HTMLElement && e.target.matches('input,textarea,[contenteditable=true]')) return
      if (e.metaKey || e.ctrlKey) {
        if (key === 'z' || (key === 'y' && window.ink.platform === 'win32')) {
          e.preventDefault()
          travel(e.shiftKey || key === 'y' ? 'redo' : 'undo')
        }
        if (key === 'd') {
          e.preventDefault()
          duplicate()
        }
        return
      }
      if (e.altKey) return
      if (key === 'escape') {
        if (menu) setMenu(false)
        else if (find) closeFind()
        else chooseTool('select')
        return
      }
      if (key === 'pageup' || key === 'pagedown') {
        e.preventDefault()
        go(index + (key === 'pageup' ? -1 : 1))
        return
      }
      if (signed) return
      if (mark) {
        if (key === 'backspace' || key === 'delete') {
          e.preventDefault()
          remove()
          return
        }
        if (key === 'enter' && mark.kind === 'text' && !(e.target instanceof HTMLButtonElement)) {
          e.preventDefault()
          edit(mark)
          return
        }
        if (['arrowleft', 'arrowright', 'arrowup', 'arrowdown'].includes(key)) {
          e.preventDefault()
          const step = e.shiftKey ? 10 : 1
          const dx = key === 'arrowleft' ? -step : key === 'arrowright' ? step : 0
          const dy = key === 'arrowup' ? -step : key === 'arrowdown' ? step : 0
          const angle = ((mark.turn - page.turn) * Math.PI) / 180
          commit(
            constrain(
              {
                ...mark,
                x: mark.x + dx * Math.cos(angle) - dy * Math.sin(angle),
                y: mark.y + dx * Math.sin(angle) + dy * Math.cos(angle),
              },
              page,
            ),
          )
          return
        }
      }
      const next = allTools.find((t) => shortcuts[t]?.toLowerCase() === key)
      if (next) chooseTool(next)
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  return (
    <div
      className="editor"
      onDrop={(e) => {
        const files = Array.from(e.dataTransfer.files)
        if (!files.some(isImageFile)) return
        // Consume images here so the outer document drop handler never tries
        // to open them as PDF or InkPage files.
        e.preventDefault()
        e.stopPropagation()
        const paper = e.target instanceof Element ? e.target.closest('.paper') : null
        insertImages(
          files,
          dropPoint(viewSize(page), paper?.getBoundingClientRect(), { x: e.clientX, y: e.clientY }),
        )
      }}
    >
      <header className="title">
        <div className="row doc-heading">
          <Btn label="返回首页" icon={Home} onClick={home} />
          <Btn label="打开文件" icon={FolderOpen} onClick={open} />
          <Divider />
          <div className="doc-name" title={book.name}>
            {book.name}
          </div>
          {dirty && <span className="dirty" title="有未保存的更改" aria-label="有未保存的更改" />}
          {signed && <span className="readonly">签名保护 · 只读</span>}
        </div>
        <div className="row doc-actions">
          <Btn label="撤销" icon={Undo2} disabled={!history.past.length} onClick={() => travel('undo')} />
          <Btn label="重做" icon={Redo2} disabled={!history.future.length} onClick={() => travel('redo')} />
          <Divider />
          <Btn
            label="查找"
            icon={Search}
            active={find}
            onClick={() => (find ? closeFind() : setFind(true))}
          />
          <Btn label="快捷键和操作说明" icon={Keyboard} onClick={help} />
          <Divider />
          <Btn
            label="打印"
            title={'打印 · ' + cmd + 'P'}
            aria-keyshortcuts={window.ink.platform === 'darwin' ? 'Meta+P' : 'Control+P'}
            icon={Printer}
            disabled={blocked}
            onClick={printDocument}
          >
            打印
          </Btn>
          <Btn
            label="保存工程"
            title={'保存工程 · ' + cmd + 'S'}
            icon={Save}
            disabled={signed}
            onClick={() => save('project')}
          >
            保存工程
          </Btn>
          <div className="export" ref={popover}>
            <Btn
              label="导出 PDF"
              title={'导出 PDF · ' + cmd + shift + 'S'}
              icon={Download}
              className="primary"
              disabled={signed}
              onClick={() => save('pdf')}
            >
              导出 PDF
            </Btn>
            <Btn
              label="更多导出选项"
              icon={ChevronDown}
              className="primary"
              onClick={() => setMenu(!menu)}
              disabled={signed}
            />
            {menu && (
              <div className="popover">
                <Btn label="导出全部页面" icon={FileDown} onClick={() => save('pdf')}>
                  导出全部页面
                </Btn>
                <Btn label="选择提取范围" icon={FileDown} disabled={locked} onClick={() => action('extract')}>
                  提取指定页面…
                </Btn>
              </div>
            )}
          </div>
        </div>
      </header>
      <div className="toolbar">
        <Btn label="页面缩略图" icon={PanelLeft} active={left} onClick={() => setLeft(!left)} />
        <div className="toolstrip" role="toolbar" aria-label="编辑工具">
          {allTools.map((t) => (
            <Fragment key={t}>
              {(t === 'edit' || t === 'highlight') && <Divider />}
              <Btn
                label={tools[t]}
                icon={icons[t]}
                active={tool === t}
                disabled={signed && t !== 'select'}
                title={tools[t] + (shortcuts[t] ? ' · ' + shortcuts[t] : '')}
                onClick={() => chooseTool(t)}
              >
                {tools[t]}
              </Btn>
            </Fragment>
          ))}
        </div>
        <Btn label="属性面板" icon={PanelRight} active={right} onClick={() => setRight(!right)} />
      </div>
      <div className="editor-body">
        {left && (
          <Pages
            book={book}
            index={index}
            go={go}
            move={move}
            add={() => action('blank')}
            merge={merge}
            locked={locked}
          />
        )}
        <Workspace
          page={page}
          source={source}
          tool={tool}
          selected={selected}
          onSelect={select}
          color={color}
          highlightColor={colors.highlight}
          highlight={
            signed
              ? undefined
              : (marks) => {
                  change(updatePage(book, id, { marks: [...page.marks, ...marks] }))
                  select(marks.at(-1)?.id)
                }
          }
          weight={weight}
          combineText={combineText}
          onText={edit}
          onAdd={add}
          onCommit={commit}
          zoom={zoom}
          setZoom={setZoom}
          onScale={(s) => (scale.current = s)}
          index={index}
          count={book.pages.length}
          go={go}
          status={signed ? '数字签名保护 · 只读' : mark ? '拖动调整位置，右下角手柄缩放' : undefined}
          hit={hit?.page === page.id ? hit : undefined}
        />
        {right && (
          <Inspector
            page={page}
            index={index}
            count={book.pages.length}
            mark={mark}
            tool={tool}
            locked={locked}
            signed={signed}
            combineText={combineText}
            setCombineText={setCombineText}
            pageAction={action}
            select={select}
            color={color}
            choose={(c) => setColors((prev) => ({ ...prev, [tool]: c }))}
            weight={weight}
            setWeight={setWeight}
            commit={commit}
            edit={edit}
            remove={remove}
            duplicate={duplicate}
            stack={stack}
            restore={restore}
          />
        )}
        {find && (
          <FindBar
            book={book}
            show={(result) => {
              setHit(result)
              if (result) go(book.pages.findIndex((p) => p.id === result.page))
            }}
            close={closeFind}
          />
        )}
      </div>
      <input
        type="file"
        ref={image}
        hidden
        accept={imageAccept}
        aria-label="选择图片"
        onChange={(e) => {
          const file = e.target.files?.[0]
          e.target.value = ''
          if (file) insertImages([file])
        }}
      />
      {dialog?.kind === 'text' && (
        <TextDialog
          key={dialog.mark.id}
          initial={dialog.mark}
          page={page}
          close={() => setDialog(undefined)}
          apply={(m) => {
            if (page.marks.some((x) => x.id === m.id)) {
              commit(m)
              select(m.id)
              setDialog(undefined)
            } else add(m, dialog.indexes)
          }}
          erase={
            dialog.mark.replaces === undefined
              ? undefined
              : () => {
                  const n = dialog.mark.replaces!
                  change(
                    updatePage(book, id, {
                      removed: [...new Set([...page.removed, ...(dialog.indexes ?? [n])])],
                      marks: page.marks.filter((m) => m.id !== dialog.mark.id),
                    }),
                  )
                  setDialog(undefined)
                  chooseTool('select')
                }
          }
        />
      )}
      {dialog?.kind === 'signature' && (
        <SignatureDialog page={page} close={() => setDialog(undefined)} apply={add} />
      )}
      {dialog?.kind === 'range' && (
        <RangeDialog
          count={book.pages.length}
          index={index}
          close={() => setDialog(undefined)}
          apply={(indices) => save('pdf', indices)}
        />
      )}
    </div>
  )
}
