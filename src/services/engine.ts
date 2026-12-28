import type { Tasks } from '../core/rpc'
let worker: Worker | undefined,
  serial = 0
const pending = new Map<number, { resolve: (data: any) => void; reject: (err: Error) => void }>()
export function task<K extends keyof Tasks>(task: K, params: Tasks[K]['in']): Promise<Tasks[K]['out']> {
  if (!worker) {
    worker = new Worker(new URL('engine.js', import.meta.url), { type: 'module' })
    worker.onmessage = ({ data: { id, result, error } }) => {
      const job = pending.get(id)
      pending.delete(id)
      if (error) job?.reject(new Error(error))
      else job?.resolve(result)
    }
    worker.onerror = () => {
      worker?.terminate()
      worker = undefined
      pending.forEach((j) => j.reject(new Error('处理引擎启动失败，请重新打开文档。')))
      pending.clear()
    }
  }
  const id = ++serial
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject })
    try {
      worker!.postMessage({ id, task, params })
    } catch (e) {
      pending.delete(id)
      reject(e)
    }
  })
}
