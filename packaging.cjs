// All runtime dependencies are bundled into out/ by esbuild.
module.exports = {
  appId: 'io.github.li1214.inkpagepdf',
  productName: 'InkPage PDF',
  copyright: 'Copyright © 2026 li1214',
  directories: { output: 'release', buildResources: 'assets' },
  files: ['out/**/*', 'package.json', '!**/node_modules/**'],
  asar: true,
  npmRebuild: false,
  ...(process.env.INKPAGE_ELECTRON_DIST ? { electronDist: process.env.INKPAGE_ELECTRON_DIST } : {}),
  mac: {
    target: ['dmg', 'zip'],
    category: 'public.app-category.productivity',
    icon: 'assets/icon.icns',
    identity: '-',
    minimumSystemVersion: '13.0',
    artifactName: 'InkPage-PDF-${version}-mac-${arch}.${ext}',
    fileAssociations: [
      { ext: 'pdf', name: 'PDF Document', role: 'Editor', rank: 'Alternate' },
      { ext: 'inkpage', name: 'InkPage Project', role: 'Editor', rank: 'Owner' },
    ],
  },
  dmg: {
    title: 'InkPage PDF',
    backgroundColor: '#eff6f5',
    contents: [
      { x: 142, y: 180, type: 'file' },
      { x: 409, y: 180, type: 'link', path: '/Applications' },
    ],
  },
  publish: null,
}
