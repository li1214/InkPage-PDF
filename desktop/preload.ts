import { contextBridge, ipcRenderer, webUtils } from 'electron'
import type { Desktop, Command } from '../src/bridge'
const api: Desktop = {
  platform: process.platform,
  version: __INKPAGE_VERSION__,
  pick: (merge) => ipcRenderer.invoke('pick', merge),
  drop: (files) =>
    ipcRenderer.invoke(
      'drop',
      files.map((f) => webUtils.getPathForFile(f)),
    ),
  recent: () => ipcRenderer.invoke('recent'),
  reopen: (id) => ipcRenderer.invoke('reopen', id),
  clearRecent: () => ipcRenderer.invoke('clearRecent'),
  pending: () => ipcRenderer.invoke('pending'),
  save: (kind, name, data) => ipcRenderer.invoke('save', kind, name, data),
  print: (name, data) => ipcRenderer.invoke('print', name, data),
  dirty: (value) => ipcRenderer.send('dirty', value),
  listen: (callback) => {
    const listener = (_: Electron.IpcRendererEvent, command: Command) => callback(command)
    ipcRenderer.on('command', listener)
    return () => {
      ipcRenderer.removeListener('command', listener)
    }
  },
}
declare const __INKPAGE_VERSION__: string
contextBridge.exposeInMainWorld('ink', api)
