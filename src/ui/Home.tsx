import { useEffect, useState } from 'react'
import {
  ArrowRight,
  BookOpen,
  Clock3,
  FilePlus2,
  FileText,
  FolderOpen,
  Keyboard,
  LockKeyhole,
  Trash2,
} from 'lucide-react'
import { Btn, cmd } from './common'
import { Background } from './Paper'
import { blankPage, type Source } from '../core/model'
import type { Recent } from '../bridge'

let fixture: Promise<Source> | undefined
export const example = () =>
  (fixture ??= fetch(new URL('sample.pdf', import.meta.url)).then(async (res) => ({
    id: 'example',
    data: new Uint8Array(await res.arrayBuffer()),
    name: '设计服务报价单（示例）.pdf',
    count: 3,
    form: false,
    signed: false,
  })))
const cover = { ...blankPage(), width: 595, height: 842, source: 'example' }
export function Home({
  open,
  blank,
  sample,
  recent,
  help,
}: {
  open: () => void
  blank: () => void
  sample: () => void
  recent: (id: string) => void
  help: () => void
}) {
  const [entries, setEntries] = useState<Recent[]>([])
  const [source, setSource] = useState<Source>()
  useEffect(() => {
    void window.ink.recent().then(setEntries)
    void example()
      .then(setSource)
      .catch(() => {})
  }, [])
  return (
    <div className="home">
      <div className="title home-head">
        <Btn label="快捷键和操作说明" icon={Keyboard} onClick={help}>
          使用说明
        </Btn>
      </div>
      <div className="welcome">
        <div className="welcome-left">
          <img src="./icon.svg" width={86} height={86} alt="" />
          <h1>InkPage PDF</h1>
          <p>直接修改原文，批注和签署 PDF。</p>
          <Btn className="primary open" icon={FolderOpen} label="打开文件" onClick={open}>
            打开文件<kbd>{cmd}O</kbd>
          </Btn>
          <Btn className="outline" icon={FilePlus2} label="新建空白文档" onClick={blank}>
            新建空白文档<kbd>{cmd}N</kbd>
          </Btn>
          <div className="drop-hint">或将 PDF、InkPage 工程拖到窗口</div>
          {!!entries.length && (
            <Btn label="打开示例" icon={BookOpen} className="link" onClick={sample}>
              打开示例文档
              <ArrowRight size={15} />
            </Btn>
          )}
        </div>
        {entries.length ? (
          <div className="recents">
            <div className="between recent-title">
              <h2>
                <Clock3 size={17} />
                最近打开
              </h2>
              <Btn
                label="清除最近记录"
                icon={Trash2}
                size={14}
                onClick={async () => {
                  await window.ink.clearRecent()
                  setEntries([])
                }}
              >
                清除记录
              </Btn>
            </div>
            <div className="recent-list">
              {entries.map((file) => (
                <button
                  key={file.id}
                  className="recent-file"
                  onClick={() => recent(file.id)}
                  title={file.name}
                >
                  <span className="file-icon">
                    <FileText size={18} />
                  </span>
                  <span className="recent-name">{file.name}</span>
                  <time>
                    {new Date(file.modified).toLocaleDateString('zh-CN', {
                      month: 'numeric',
                      day: 'numeric',
                    })}
                  </time>
                </button>
              ))}
            </div>
          </div>
        ) : (
          <button className="home-example" aria-label="打开示例" onClick={sample}>
            <div className="preview-pile">
              <div className="back-page" />
              <div className="front-page">
                {source && <Background page={cover} source={source} scale={0.59} thumb />}
                <svg className="scribble" viewBox="0 0 200 62" fill="none">
                  <path
                    d="M8 46Q75 15 98 9Q122 4 88 31Q60 50 42 54Q38 50 81 29Q108 15 110 21Q112 25 101 40Q109 38 121 30Q114 49 152 32Q185 18 193 20"
                    stroke="currentColor"
                    strokeWidth="2.6"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </svg>
              </div>
            </div>
            <div className="example-link">
              <span>
                <b>设计服务报价单</b>
                <small>内置示例 · 3 页</small>
              </span>
              <span>
                打开试试 <ArrowRight size={17} />
              </span>
            </div>
          </button>
        )}
      </div>
      <div className="welcome-foot">
        <LockKeyhole size={14} />
        文档仅在本机处理<span>·</span>v{window.ink.version}
      </div>
    </div>
  )
}
