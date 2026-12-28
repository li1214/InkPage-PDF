import type { FileData } from './core/document'
export type SaveKind = 'project' | 'pdf'
export type Command =
  | 'open'
  | 'blank'
  | 'export'
  | 'print'
  | 'save'
  | 'home'
  | 'merge'
  | 'find'
  | 'zoomIn'
  | 'zoomOut'
  | 'fit'
  | 'help'
  | 'external'
  | 'undo'
  | 'redo'
export type Recent = { id: string; name: string; modified: number }
export type Desktop = {
  platform: string
  version: string
  pick: (merge: boolean) => Promise<FileData[]>
  drop: (files: File[]) => Promise<FileData[]>
  recent: () => Promise<Recent[]>
  reopen: (id: string) => Promise<FileData[]>
  clearRecent: () => Promise<void>
  pending: () => Promise<FileData[]>
  save: (kind: SaveKind, name: string, data: Uint8Array) => Promise<string | null>
  print: (name: string, data: Uint8Array) => Promise<'submitted' | 'cancelled'>
  dirty: (dirty: boolean) => void
  listen: (callback: (command: Command) => void) => () => void
}
declare global {
  interface Window {
    ink: Desktop
  }
}
