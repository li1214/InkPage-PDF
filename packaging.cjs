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
  win: {
    target: ['nsis', 'zip'],
    icon: 'assets/icon.png',
    requestedExecutionLevel: 'asInvoker',
    signExecutable: false,
    artifactName: 'InkPage-PDF-${version}-win-${arch}.${ext}',
    fileAssociations: [
      { ext: 'inkpage', name: 'InkPage Project', description: 'InkPage PDF 可编辑工程', role: 'Editor' },
    ],
  },
  nsis: {
    oneClick: true,
    perMachine: false,
    runAfterFinish: false,
    createDesktopShortcut: true,
    createStartMenuShortcut: true,
    packElevateHelper: false,
    deleteAppDataOnUninstall: false,
    installerLanguages: ['zh_CN', 'en_US'],
    artifactName: 'InkPage-PDF-${version}-win-${arch}-setup.${ext}',
  },
  publish: null,
}
