# InkPage PDF

离线中文 PDF 编辑器。可以直接改报价单上的客户名称，拖入透明 PNG，添加签名和批注，整理页序，然后从当前画面打印。

0.2.0 使用 Rust 编写桌面界面、编辑逻辑与后台任务。界面由 egui 直接绘制，PDFium 原生库负责解析、渲染与写入。应用不打包 Chromium，无需 Electron、WebView 或网络服务。

![修改报价单后添加签名并标注合计金额](docs/images/annotations.png)

## 下载 v0.2.0 公开预览版

[版本说明](https://github.com/li1214/InkPage-PDF/releases/tag/v0.2.0) · [SHA-256 校验清单](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/SHA256SUMS.txt) · [校验方法](docs/PREVIEW.md#文件校验) · [核对构建与测试](https://github.com/li1214/InkPage-PDF/actions/runs/52299965402)

| 平台 | 下载 | 安装方法 |
| --- | --- | --- |
| macOS 13 及以上，Apple 芯片与 Intel 通用 | [DMG · 23.8 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/InkPage-PDF-0.2.0-mac-universal.dmg) 或 [ZIP · 21.4 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/InkPage-PDF-0.2.0-mac-universal.zip) | 把 InkPage PDF 拖到「应用程序」。升级时替换原来的应用 |
| Windows x64 安装版 | [安装程序 · 12.6 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/InkPage-PDF-0.2.0-win-x64-setup.exe) | 安装到当前用户，关联 `.inkpage` 工程，保留默认 PDF 阅读器 |
| Windows x64 免安装版 | [ZIP · 16.6 MiB](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/InkPage-PDF-0.2.0-win-x64.zip) | 完整解压，运行目录中的 **InkPage PDF.exe** |

Windows 版需要支持 Direct3D 12 的系统环境。Mac 版采用临时签名，未经 Apple Developer ID 签名和公证。Windows 版没有商业代码签名。系统可能提示无法验证开发者或发布者，请核对来源及校验清单。

升级前请保存手上的工程并退出旧版。Windows 安装版可直接升级 0.1.3，程序会沿用原安装位置并清理旧运行组件。使用免安装版时请解压到新文件夹。可以继续打开 [0.1.3](https://github.com/li1214/InkPage-PDF/releases/tag/v0.1.3) 的工程文件。打开后先核对字体、排版和图片，再另存一份副本。

## 性能

从 0.1.3 到 0.2.0，Mac 通用 DMG 从 227.1 MiB 降至 23.8 MiB，Windows x64 安装程序从 124.8 MiB 降至 12.6 MiB。

在同一台 Mac mini M4 上，通用版应用由约 506 MiB 缩至约 43 MiB。在本机候选包复测中，旧版和原生版各交替启动 7 次。去掉各自首轮后，主窗口上屏耗时中位数由 692 毫秒降至 421 毫秒，首页物理内存占用由 361 MiB 降至 213 MiB。

快速翻页时优先绘制当前页，在后台准备相邻页。缩放中先使用已有画面，停止后再按新比例清晰渲染。撤销记录共享没有改动的页面和图片。在 128 页中文对账单上，连续翻 64 页、每次等画面清晰的单页耗时中位数约为 9 毫秒。不同文件、屏幕和硬件的表现会有差异，详见[实测方法和数据](docs/TESTING.md#性能复测)。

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
- 图片在本机解码。单张至多 24 MiB、6,400 万像素，长边超过 3000 像素时会按比例缩小后嵌入。每次拖入至多 100 张，合计至多 128 MiB，转换后单批图片至多 96 MiB。动画只插入首帧。图片和文档请分开拖放。
- 一次选择至多 100 份文档，源 PDF 合计至多 128 MiB，编辑文档至多 2,000 页，单个工程至多 256 MiB。实际可用容量还受内存及文档复杂度影响。

## 源码构建

使用 Rust 1.101.0、Python 3.11 及以上和相应平台的编译工具。构建时需下载 Cargo.lock 中的依赖及固定版本的 PDFium。Python 只用于构建和验证。

**macOS** 需要 Xcode 命令行工具。用以下命令准备两种架构，日常开发只需准备当前架构。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python3 scripts/prepare_pdfium.py aarch64-apple-darwin x86_64-apple-darwin
cargo run --locked --release
python3 scripts/package_mac.py
```

**Windows x64** 需要 Visual Studio C++ 桌面生成工具、Windows SDK、NASM 及 NSIS 3。使用 MSVC 工具链，将 NASM 和 NSIS 加入 PATH。

```powershell
python scripts/prepare_pdfium.py x86_64-pc-windows-msvc
cargo run --locked --release
python scripts/package_windows.py
```

安装包默认生成在 `release/`。重复打包时请用 `INKPAGE_MAC_DIR` 或 `INKPAGE_WIN_DIR` 指向新的输出目录。测试指令、应用结构和兼容性范围见[验证指南](docs/TESTING.md)。

## 来源和许可

页面画布、矢量笔迹和对象写入顺序沿用了 [ShizukuIchi/pdf-editor](https://github.com/ShizukuIchi/pdf-editor) 的思路与开源实现。历史 Electron 代码在 [v0.1.3 标签](https://github.com/li1214/InkPage-PDF/tree/v0.1.3) 中保留。Mac 使用 AppKit、ImageIO 和 PDFKit 处理系统菜单、拖放、图片和打印。Windows 使用 Direct3D 12 和 Win32 接口。

InkPage PDF 的代码采用 [MIT 许可](LICENSE)。字体及第三方组件保留其各自的许可，详见[第三方声明](THIRD_PARTY_NOTICES.md)。
