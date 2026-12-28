import { readFile, writeFile } from 'node:fs/promises'
import {
  PDFDocument,
  rgb,
  StandardFonts,
  setStrokingColor,
  setLineWidth,
  pushGraphicsState,
  popGraphicsState,
  setTextRenderingMode,
  TextRenderingMode,
} from 'pdf-lib'
import fontkit from '@pdf-lib/fontkit'

// Fictional, bilingual fixture with real selectable text, colored backgrounds,
// thin table rules, and an empty signature line. Distributed for hands-on use.
export async function example(path) {
  const pdf = await PDFDocument.create()
  pdf.registerFontkit(fontkit)
  const cn = await pdf.embedFont(await readFile('assets/NotoSansSC-Regular.ttf'), {
    subset: true,
    features: { liga: false, kern: false },
  })
  const latin = await pdf.embedFont(StandardFonts.HelveticaBold)
  pdf.setTitle('设计服务报价单 · 示例文档')
  pdf.setAuthor('InkPage PDF')
  pdf.setCreator('InkPage PDF')
  pdf.setProducer('InkPage PDF')
  pdf.setCreationDate(new Date('2026-01-01T00:00:00Z'))
  pdf.setModificationDate(new Date('2026-01-01T00:00:00Z'))
  const col = (h) =>
    rgb(parseInt(h.slice(0, 2), 16) / 255, parseInt(h.slice(2, 4), 16) / 255, parseInt(h.slice(4), 16) / 255)
  const ink = col('182f39'),
    teal = col('08796c'),
    light = col('e6f5f0'),
    gray = col('60737c'),
    rule = col('dce5e7'),
    white = rgb(1, 1, 1)
  const H = 842
  let page
  function txt(t, x, y, size = 11, color = ink, bold = false, font = cn) {
    if (bold)
      page.pushOperators(
        pushGraphicsState(),
        setStrokingColor(color),
        setLineWidth(size * 0.032),
        setTextRenderingMode(TextRenderingMode.FillAndOutline),
      )
    page.drawText(t, { x, y: H - y, size, color, font })
    if (bold) page.pushOperators(popGraphicsState())
  }
  const num = (t, x, y, size = 10, color = gray) => txt(t, x, y, size, color, false, latin)
  const box = (x, y, width, height, color) =>
    page.drawRectangle({ x, y: H - y - height, width, height, color })
  const line = (x, y, w, color = rule, thickness = 0.75) =>
    page.drawLine({ start: { x, y: H - y }, end: { x: x + w, y: H - y }, thickness, color })
  function heading(no, title, en) {
    page = pdf.addPage([595, H])
    page.drawSvgPath('M0 23 L12 0 L18 12 L24 4 L35 23Z', { x: 48, y: H - 43, color: teal })
    txt('青屿设计', 92, 62, 15, teal, true)
    num('QINGYU   /   STUDIO', 386, 59, 10, teal)
    line(48, 82, 499)
    txt(title, 48, 143, 29, ink, true)
    num(en, 49, 167, 10, gray)
    box(424, 115, 123, 30, light)
    num('QY  /  2026 - 018', 444, 134, 11, teal)
    line(48, 773, 499)
    txt('示例文档   ·   所有名称与金额均为虚构', 48, 796, 9, gray)
    num('0' + no + '  /  03', 508, 796, 10, teal)
  }
  heading(1, '设计服务报价单', 'DESIGN SERVICES   /   QUOTATION')
  txt('客户名称', 48, 222, 10, gray)
  txt('栖岸生活馆', 48, 246, 15, ink, true)
  txt('项目名称', 237, 222, 10, gray)
  txt('秋季品牌视觉设计', 237, 246, 14, ink, true)
  txt('报价日期', 446, 222, 10, gray)
  txt('2026.09.12', 446, 246, 13, ink, true)
  box(48, 283, 499, 38, teal)
  ;['服务项目', '单价（元）', '数量', '小计（元）'].forEach((t, i) =>
    txt(t, [64, 265, 370, 463][i], 307, 10, white, true),
  )
  const rows = [
    ['品牌视觉提案', '3,600.00', '1 套', '3,600.00'],
    ['产品包装设计', '1,200.00', '2 款', '2,400.00'],
    ['宣传海报设计', '600.00', '3 张', '1,800.00'],
    ['门店物料延展', '800.00', '1 组', '800.00'],
  ]
  rows.forEach((row, i) => {
    if (i % 2 === 1) box(48, 321 + i * 44, 499, 44, col('f6f9f9'))
    row.forEach((t, j) => txt(t, [64, 265, 370, 464][j], 348 + i * 44, 11))
    line(48, 365 + i * 44, 499)
  })
  box(48, 497, 499, 58, light)
  txt('含税合计', 64, 532, 12, teal, true)
  txt('¥ 8,600.00', 428, 533, 17, teal, true)
  txt('报价说明', 48, 602, 13, ink, true)
  txt('本报价自出具之日起 15 天内有效。服务内容与交付时间详见下一页。', 48, 630, 11, gray)
  txt('方案含两轮集中修改，确认后交付可编辑源文件与印刷版 PDF。', 48, 652, 11, gray)
  txt('客户签字', 48, 720, 11, gray)
  line(107, 724, 178)
  txt('确认日期', 342, 720, 11, gray)
  line(401, 724, 146)
  heading(2, '项目交付计划', 'PROJECT SCHEDULE   /   MILESTONES')
  const steps = [
    ['01', '需求与风格确认', '第 1 至 2 个工作日', '确定品牌关键词、交付清单与素材使用范围。'],
    ['02', '视觉提案', '第 3 至 6 个工作日', '提供两套风格方向，选定其中一套进行深化。'],
    ['03', '设计延展', '第 7 至 10 个工作日', '完成包装、海报和门店物料设计，集中校对文字及尺寸。'],
    ['04', '文件交付', '第 11 至 12 个工作日', '确认终稿后归档源文件，同时附上打印用 PDF 及预览图。'],
  ]
  steps.forEach(([n, t, d, c], i) => {
    const y = 220 + i * 120
    box(48, y, 56, 56, light)
    num(n, 63, y + 36, 22, teal)
    txt(t, 126, y + 18, 16, ink, true)
    txt(d, 401, y + 18, 10, teal)
    txt(c, 126, y + 48, 11, gray)
    line(48, y + 88, 499)
  })
  txt('如需调整节点，双方可在下一页填写补充意见。', 48, 724, 11, teal)
  heading(3, '交付确认单', 'DELIVERY   /   ACCEPTANCE')
  txt('请核对以下材料，并在对应项目旁做标记。', 48, 225, 12, gray)
  ;['视觉规范与品牌配色', '产品包装及刀版文件', '宣传海报印刷稿', '门店展示物料与预览图'].forEach((v, i) => {
    const y = 273 + i * 48
    page.drawRectangle({ x: 50, y: H - y - 1, width: 12, height: 12, borderWidth: 1, borderColor: teal })
    txt(v, 77, y, 12)
    line(48, y + 18, 499)
  })
  txt('补充意见', 48, 507, 14, ink, true)
  for (const y of [559, 612, 665]) line(48, y, 499)
  txt('客户签字', 48, 727, 11, gray)
  line(107, 731, 178)
  txt('确认日期', 342, 727, 11, gray)
  line(401, 731, 146)
  await writeFile(path, await pdf.save())
}
