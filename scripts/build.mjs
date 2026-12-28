import { readFile, cp, mkdir, rm } from 'node:fs/promises'
import { build } from 'esbuild'
import { example } from './example.mjs'

const meta = JSON.parse(await readFile('package.json', 'utf8'))
await rm('out', { force: true, recursive: true })
await mkdir('out/ui', { recursive: true })
const defines = { __INKPAGE_VERSION__: JSON.stringify(meta.version), 'process.env.NODE_ENV': '"production"' }
const compile = (input, path, desktop = false) =>
  build({
    entryPoints: [input],
    outfile: 'out/' + path,
    bundle: true,
    target: desktop ? 'node22' : 'chrome135',
    format: desktop ? 'cjs' : 'esm',
    platform: desktop ? 'node' : 'browser',
    external: desktop ? ['electron'] : ['./NotoSansSC-Regular.ttf'],
    define: defines,
    jsx: 'automatic',
    minify: true,
    legalComments: 'eof',
    logLevel: 'warning',
  })
const pdfjs = 'node_modules/pdfjs-dist/'
const copies = {
  'src/index.html': 'ui/index.html',
  'assets/icon.svg': 'ui/icon.svg',
  'assets/NotoSansSC-Regular.ttf': 'ui/NotoSansSC-Regular.ttf',
  'node_modules/@embedpdf/pdfium/dist/pdfium.wasm': 'ui/pdfium.wasm',
  [pdfjs + 'build/pdf.worker.min.mjs']: 'ui/pdf.worker.mjs',
  [pdfjs + 'build/pdf.renderer.min.mjs']: 'ui/pdf.renderer.mjs',
  LICENSE: 'LICENSE',
  'THIRD_PARTY_NOTICES.md': 'THIRD_PARTY_NOTICES.md',
}
for (const dir of ['cmaps', 'standard_fonts', 'wasm', 'iccs']) copies[pdfjs + dir] = 'ui/' + dir
for (const [i, file] of Object.entries({
  'pdf-lib': 'LICENSE.md',
  '@pdf-lib/standard-fonts': 'LICENSE.md',
  '@pdf-lib/upng': 'LICENSE',
  'pdfjs-dist': 'LICENSE',
  '@embedpdf/pdfium': 'LICENSE',
  electron: 'LICENSE',
  'lucide-react': 'LICENSE',
  react: 'LICENSE',
  'react-dom': 'LICENSE',
  scheduler: 'LICENSE',
  tslib: 'LICENSE.txt',
  pako: 'LICENSE',
})) {
  copies['node_modules/' + i + '/' + file] = 'licenses/' + i.replaceAll('/', '-') + '.txt'
}
copies['node_modules/@embedpdf/pdfium/LICENSE.pdfium'] = 'licenses/pdfium.txt'
await cp('licenses', 'out/licenses', { recursive: true })
await Promise.all([
  compile('desktop/main.ts', 'main.cjs', true),
  compile('desktop/preload.ts', 'preload.cjs', true),
  compile('src/main.tsx', 'ui/app.js'),
  compile('src/core/worker.ts', 'ui/engine.js'),
  ...Object.entries(copies).map(([a, b]) => cp(a, 'out/' + b, { recursive: true })),
  example('out/ui/sample.pdf'),
])
console.log('InkPage PDF ' + meta.version + ' built.')
