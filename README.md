# InkPage PDF

一款离线使用的中文桌面 PDF 编辑器。适合修改报价单里的客户名称、填写日期、手写签名、标记审阅意见，以及把多份材料整理成一个 PDF。内置三页虚构报价单，可直接试用。

![在报价单中替换客户名称、标出合计金额并签名](docs/images/annotations.png)

## 下载 v0.1.2 公开预览版

[版本说明](https://github.com/li1214/InkPage-PDF/releases/tag/v0.1.2) · [SHA-256 校验清单](https://github.com/li1214/InkPage-PDF/releases/download/v0.1.2/SHA256SUMS.txt) · [校验方法](docs/PREVIEW.md#文件校验) · [该版本的构建与测试](https://github.com/li1214/InkPage-PDF/actions/runs/52251412286)

| 平台 | 下载 | 安装方法 |
| --- | --- | --- |
| macOS 13 及以上，Apple 芯片和 Intel 通用 | [DMG · 227.0 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.1.2/InkPage-PDF-0.1.2-mac-universal.dmg) 或 [ZIP · 220.0 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.1.2/InkPage-PDF-0.1.2-mac-universal.zip) | 打开 DMG 或解压 ZIP，把 **InkPage PDF** 拖到「应用程序」 |
| Windows x64 安装版 | [安装程序 · 124.8 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.1.2/InkPage-PDF-0.1.2-win-x64-setup.exe) | 安装到当前用户，关联 `.inkpage` 工程，保留原来的默认 PDF 阅读器 |
| Windows x64 免安装版 | [ZIP · 157.5 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.1.2/InkPage-PDF-0.1.2-win-x64.zip) | 完整解压，运行目录中的 **InkPage PDF.exe** |

请核对来源和 SHA-256 校验值。Mac 版采用临时签名，未通过 Apple Developer ID 签名和公证。Windows 版没有商业代码签名。系统可能提示无法验证开发者。

本版已在 Apple 芯片 Mac、Intel Mac 和 Windows Server 2025 x64 上实测。Windows 10 和 11 桌面系统尚未单独验证。

## 从示例开始

1. 选择「打开试试」，或拖入自己的 PDF。
2. 点击「编辑原文」，选择带边框的客户名称。输入新名称并点击「应用」。默认合并同一行内紧邻、样式相近的文字片段。只想改一段时，取消勾选右侧的「合并相邻文字」。可恢复本页原文，也可以逐步撤销。
3. 选择「添加文字」，在签字处旁边点击并输入日期。选择「签名」手写签名后，把笔迹拖到签字处。
4. 将 PNG 截图或透明图片直接拖到 PDF 页面，松开即可插入。拖动图片调整位置，拖动右下角手柄缩放。一次拖入多张时，可同时撤销。也可点击工具栏的「图片」居中插入。
5. 需要纸质文件时，直接点击右上角的 **打印**，或选择「文件 → 打印…」。Mac 上按 `⌘P`，Windows 上按 `Ctrl+P`。在系统打印窗口选择打印机、页码和份数，确认后提交。无需先保存工程或导出 PDF。
6. **保存工程** 会生成包含原件和可编辑对象的 `.inkpage` 文件，适合下次继续修改。**导出 PDF** 会把修改写入新文档，适合交付。请保留原件并在常用阅读器中复核结果。

![原文编辑模式下显示可选文字对象](docs/images/editable.png)

## 功能

| 工作 | 可用操作 |
| --- | --- |
| 阅读与查找 | 页面缩略图、跨页查找、同一行跨片段搜索、复制原文、选区高亮、适合页面或宽度、跳页、缩放 |
| 文字与图像 | 修改或删除可识别原文，插入多行中文文字和图片，支持 PNG、JPEG、WebP、GIF、BMP、AVIF，设置字号、颜色和粗体 |
| 签字与标记 | 手写矢量签名、画笔、矩形、箭头、区域高亮，对象复制、移动、等比缩放和图层排序 |
| 页面整理 | 新建 A4、追加和合并 PDF、插入空白页、复制、删除、旋转、拖动排序、按页码提取 |
| 直接打印 | 按当前页序打印已应用的修改，包括替换文字、批注、签名和图片。取消或提交后仍可继续编辑，保留撤销历史和未保存提醒 |
| 文件管理 | 最近文件、清除记录、80 步撤销、重做、未保存提醒、原件覆盖保护、工程重开 |

工具快捷键包括 `V` 选择、`E` 编辑原文、`T` 添加文字、`H` 高亮、`P` 画笔、`R` 矩形、`A` 箭头。方向键微调，按住 Shift 移动 10 个单位。点击键盘图标查看完整说明。

## 兼容性和隐私

- 文档在本机处理。最近记录在本机保存最多 10 个文件路径，可从首页清除。工程会保留原始 PDF、图片与签名笔迹，请妥善保管。
- 打印时，应用在内存中生成打印稿，不另存文件，也不覆盖原件。确认打印后，任务由操作系统和所选打印机处理，可能保留排队记录或打印数据。
- 原文编辑针对页面上能识别的文字对象。合并范围依赖 PDF 字符位置和样式，请留意选框和弹窗内的文字。PDFium 移除目标对象后，写入使用内置 Noto Sans SC 的新字。原字体、字距和行宽可能变化。扫描图片、转曲文字和部分复杂嵌套内容无法直接改字，本版没有 OCR 或段落自动重排。
- 导出时新增标记写入页面内容。继续单独调整签名或图片请打开工程文件。原文修改和删页都不能保证清除隐藏内容、附件或历史数据，**请勿用于机密脱敏**。手写笔迹不验证签署人身份。
- 加密文件会提示无法打开。检测到数字签名的文件只允许阅读和打印未修改的原件。交互表单限制页面整理，打开后请核验关键字段。合并、提取及重排可能影响书签、目录和内部链接。
- 图片在本机解码。单张至多 24 MiB，长边超过 3000 像素时会按比例缩小后嵌入。每次拖入至多 100 张，合计至多 128 MiB。动画只插入首帧。图片和文档请分开拖放。
- 一次选择至多 100 份文档，源 PDF 合计至多 128 MiB，编辑文档至多 2,000 页，单个工程至多 256 MiB。实际可用容量还受内存及文档复杂度影响。

## 源码构建

使用 Node.js 24 和 npm，打包需要下载 Electron 运行时。项目已包含静态中文字体。在项目根目录运行以下命令。

```sh
npm ci
npm start
```

| 命令 | 用途 |
| --- | --- |
| `npm run verify` | 类型检查、核心测试和真实桌面窗口回归 |
| `npm run format:check` | 检查源码排版 |
| `npm run dist:mac` | 在 macOS 生成通用 DMG 和 ZIP 到 `release/` |
| `npm run test:packaged:mac` | 启动打包后的 Mac 应用并执行桌面回归 |
| `npm run dist:win` | 在 Windows 上生成 x64 安装包和 ZIP 到 `release/` |
| `npm run test:packaged:win` | 在 Windows 上启动打包后的 EXE，检查桌面编辑和资源管理器文件入口 |

测试步骤和额外的 PDF 兼容性检查见 [验证指南](docs/TESTING.md)。

## 来源和许可

基于 [ShizukuIchi/pdf-editor](https://github.com/ShizukuIchi/pdf-editor) 的页面画布、矢量笔迹和按顺序写入对象的实现开发。桌面程序使用 Electron、React 和 TypeScript，PDF.js 负责预览，PDFium 负责读取和移除原文字对象，pdf-lib 和 fontkit 处理输出、字体及页面整理。

InkPage PDF 新增代码采用 [MIT 许可](LICENSE)。上游、字体和随软件分发的其他组件各自保留原有许可，详见 [第三方声明](THIRD_PARTY_NOTICES.md)。
