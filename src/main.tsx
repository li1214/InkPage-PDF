import { useCallback, useEffect, useRef, useState, type DragEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { CircleAlert, CheckCircle2, FileUp, LoaderCircle } from 'lucide-react'
import { blankBook, uid, type Book } from './core/model'
import type { FileData } from './core/document'
import { task } from './services/engine'
import { closePreviews } from './services/preview'
import { isImageFile } from './services/image'
import { Btn, KeyHints, Modal } from './ui/common'
import { Home, example } from './ui/Home'
import { Editor, type Work } from './ui/Editor'
import './styles.css'

type DocumentState = { book: Book; key: string; modified: boolean }
function App() {
  const [doc, setDoc] = useState<DocumentState>()
  const [dirty, setDirty] = useState(false)
  const [busy, setBusy] = useState('')
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')
  const [help, setHelp] = useState(false)
  const [confirm, setConfirm] = useState<{ apply: () => void }>()
  const [drop, setDrop] = useState<'document' | 'image' | 'file'>()
  const [pending, setPending] = useState(true)
  const loading = useRef(false)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const notice = useCallback((text: string) => {
    clearTimeout(timer.current)
    setMessage(text)
    timer.current = setTimeout(() => setMessage(''), 3500)
  }, [])
  const work: Work = useCallback(async (label, fn) => {
    if (loading.current) return
    loading.current = true
    setBusy(label)
    try {
      await fn()
    } catch (e) {
      console.error(e)
      const reason =
        e instanceof Error
          ? e.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')
          : '请检查文件后重试。'
      setError(reason)
    } finally {
      loading.current = false
      setBusy('')
    }
  }, [])
  const setDocument = (book?: Book, modified = false) => {
    closePreviews()
    setMessage('')
    setDirty(modified)
    document.title = 'InkPage PDF'
    setDoc(book ? { book, key: uid(), modified } : undefined)
  }
  function guard(apply: () => void) {
    if (dirty) setConfirm({ apply })
    else apply()
  }
  function openFiles(fetchFiles: () => Promise<FileData[]>) {
    void work('正在打开文档', async () => {
      const files = await fetchFiles()
      if (!files.length) return
      const book = await task('open', files)
      guard(() => setDocument(book, files.length > 1))
    })
  }
  const open = () => openFiles(() => window.ink.pick(false))
  const blank = () => guard(() => setDocument(blankBook()))
  const home = () => guard(() => setDocument())
  const sample = () => openFiles(async () => [await example()])
  const blocked = !!(busy || help || error || confirm)
  useEffect(() => {
    window.ink.dirty(dirty)
  }, [dirty])
  // An Explorer or Finder request can arrive during a save or a modal edit.
  // Keep it in the main process until the operation has finished.
  useEffect(() => {
    if (!pending || blocked || loading.current) return
    const receive = () => {
      if (document.querySelector('dialog[open]') || loading.current) return
      setPending(false)
      openFiles(() => window.ink.pending())
    }
    const modal = document.querySelector('dialog[open]')
    if (!modal) return receive()
    const observer = new MutationObserver(receive)
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['open'],
    })
    return () => observer.disconnect()
  }, [pending, blocked, dirty])
  useEffect(() =>
    window.ink.listen((command) => {
      if (command === 'external') return setPending(true)
      if (blocked || document.querySelector('dialog[open]')) return
      if (command === 'open') open()
      if (command === 'home') home()
      if (command === 'print' && !doc) notice('请先打开 PDF 或新建空白文档，再打印。')
      if (command === 'blank') blank()
      if (command === 'help') setHelp(true)
    }),
  )
  // While zooming, PDF.js may replace the text layer under a stationary drag.
  // Accept file drags on entry as well as movement across the new target.
  function acceptDrag(e: DragEvent<HTMLDivElement>) {
    if (!e.dataTransfer.types.includes('Files')) return
    e.preventDefault()
    if (blocked || document.querySelector('dialog[open]')) {
      e.dataTransfer.dropEffect = 'none'
      return
    }
    e.dataTransfer.dropEffect = 'copy'
    const items = Array.from(e.dataTransfer.items).filter((i) => i.kind === 'file')
    setDrop(
      items.some((i) => i.type.startsWith('image/'))
        ? 'image'
        : items.length && items.every((i) => i.type === 'application/pdf')
          ? 'document'
          : 'file',
    )
  }
  return (
    <div
      className="app"
      data-platform={window.ink.platform}
      data-drop={drop}
      onDragEnter={acceptDrag}
      onDragOver={acceptDrag}
      onDragLeave={(e) => {
        if (!e.relatedTarget) setDrop(undefined)
      }}
      onDropCapture={(e) => {
        setDrop(undefined)
        if (blocked || document.querySelector('dialog[open]')) {
          e.preventDefault()
          e.stopPropagation()
        }
      }}
      onDrop={(e) => {
        e.preventDefault()
        const files = Array.from(e.dataTransfer.files)
        if (files.some(isImageFile)) {
          notice('请先打开 PDF 或新建空白文档，再拖入图片。')
          return
        }
        if (files.length) openFiles(() => window.ink.drop(files))
      }}
    >
      {doc ? (
        <Editor
          key={doc.key}
          initial={doc.book}
          modified={doc.modified}
          work={work}
          setDirty={setDirty}
          notice={notice}
          home={home}
          open={open}
          help={() => setHelp(true)}
          blocked={blocked}
        />
      ) : (
        <Home
          open={open}
          blank={blank}
          sample={sample}
          recent={(id) => openFiles(() => window.ink.reopen(id))}
          help={() => setHelp(true)}
        />
      )}
      {message && !blocked && (
        <div className="toast" role="status">
          <CheckCircle2 size={16} />
          {message}
        </div>
      )}
      {busy && (
        <div className="busy">
          <div>
            <LoaderCircle size={21} className="spin" />
            {busy}…
          </div>
        </div>
      )}
      {drop &&
        (doc && drop !== 'document' ? (
          <div className="drop-tip">
            <FileUp size={16} />
            {doc.book.sources.some((s) => s.signed)
              ? '文档受数字签名保护，无法插入图片'
              : drop === 'image'
                ? '拖到页面上，松开插入图片'
                : '可插入图片，或打开 PDF 和工程文件'}
          </div>
        ) : (
          <div className="drop-screen">
            <FileUp size={40} />
            {drop === 'image' ? '请先打开 PDF 或新建空白文档' : '松开以打开文档'}
          </div>
        ))}
      {help && <KeyHints close={() => setHelp(false)} />}
      {error && (
        <Modal title="操作未完成" close={() => setError('')}>
          <div className="error-panel">
            <CircleAlert size={23} />
            <p>{error}</p>
          </div>
          <div className="modal-footer end">
            <Btn label="知道了" className="primary" data-focus onClick={() => setError('')}>
              知道了
            </Btn>
          </div>
        </Modal>
      )}
      {confirm && (
        <Modal title="有尚未保存的更改" close={() => setConfirm(undefined)}>
          <p className="confirm-copy">继续将丢失当前更改。你可以返回编辑器，先保存工程或导出 PDF。</p>
          <div className="modal-footer end">
            <Btn label="继续编辑" className="outline" data-focus onClick={() => setConfirm(undefined)}>
              继续编辑
            </Btn>
            <Btn
              label="放弃更改"
              className="destructive"
              onClick={() => {
                setConfirm(undefined)
                confirm.apply()
              }}
            >
              放弃更改
            </Btn>
          </div>
        </Modal>
      )}
    </div>
  )
}
createRoot(document.getElementById('root')!).render(<App />)
