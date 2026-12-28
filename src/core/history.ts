import type { Book } from './model'
export type State = { book: Book; page: string }
export type History = { past: State[]; now: State; future: State[] }
export type Action =
  { type: 'change'; state: State } | { type: 'nav'; id: string } | { type: 'undo' | 'redo' }
export function begin(book: Book): History {
  return { past: [], now: { book, page: book.pages[0].id }, future: [] }
}
export function transact(h: History, action: Action): History {
  switch (action.type) {
    case 'change':
      if (h.now.book === action.state.book) return h
      return { past: [...h.past.slice(-79), h.now], now: action.state, future: [] }
    case 'nav':
      return { ...h, now: { ...h.now, page: action.id } }
    case 'undo':
      return h.past.length
        ? { past: h.past.slice(0, -1), now: h.past.at(-1)!, future: [h.now, ...h.future] }
        : h
    case 'redo':
      return h.future.length ? { past: [...h.past, h.now], now: h.future[0], future: h.future.slice(1) } : h
  }
}
