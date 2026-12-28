import { win32 } from 'node:path'

// Explorer supplies absolute paths, including spaces and non-ASCII characters.
// Ignore Chromium switches, URLs, device namespaces and alternate data streams.
export function windowsDocuments(args: string[]) {
  const paths = args.filter((arg) => {
    if (!/^[a-z]:[\\/]/i.test(arg) || /[:\0-\x1f]/.test(arg.slice(2))) return false
    return ['.pdf', '.inkpage'].includes(win32.extname(arg).toLowerCase())
  })
  return [...new Set(paths.map((path) => win32.normalize(path)))]
}
