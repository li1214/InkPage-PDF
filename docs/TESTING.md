# 验证指南

使用 Node.js 24，在有桌面会话的机器上执行 `npm ci`。以下测试仅使用项目生成的虚构示例。测试会在系统临时目录创建独立应用配置，并将输出保存到本地的 `test-results/`。

## 自动测试

```sh
npm run format:check
npm run verify
```

- `npm run check` 检查主进程、沙盒桥接、页面、工作线程和测试的 TypeScript 类型。
- `npm test` 验证真实文字对象移除、导出后检索、中文逐字渲染、四向旋转与裁切偏移、重复页独立性、工程往返、页码解析、表单与签名保护、撤销分支、坏文件和原件保护。文字测试分别检查提取结果和实际像素。
- `npm run test:app` 构建并驱动真正的 Electron 窗口。Playwright 用预先指定的路径代替操作系统文件选择器的返回值。文档处理、进程通信和文件读写均使用程序自身实现。测试采用独立应用配置。Mac 测试窗口在后台运行，Windows 会显示窗口以便截取实际绘制的画面，测试期间请勿手动操作该窗口。
- `tests/drop.mjs` 通过 Chromium 拖放事件传入磁盘上的真实文件。覆盖中文路径、透明 PNG、JPEG、旋转和缩放后的位置、边缘约束、多图撤销与重做、工程重开、导出、混合文件提示和签名只读保护。
- `tests/print.mjs` 从打印按钮、文件菜单及快捷键进入，实际运行工作线程、进程通信和隔离的 Chromium PDF 查看器。测试仅替换最后的打印机调用，在同一查看器上用 `printToPDF` 输出校样，模拟提交、取消、打印设置无效和无可用打印机。检查单次触发、不调用保存对话框、未保存状态与最近文件不变、打印视图及内存地址已清理。CI 不调用系统打印面板，也不会向打印机发送任务。
- 桌面测试会故意尝试覆盖输入 PDF、打开损坏文件以及将损坏图片和正常图片一起拖入。对应错误日志属于预期结果。以最终进程退出码和断言为准。

## 可选的独立 PDF 检查

使用 Python 3.12 或更高版本，建议在单独的虚拟环境中运行。先完成上述桌面测试。

```sh
python3 -m pip install -r scripts/requirements-test.txt
python3 scripts/interop.py prepare
node tests/independent.mjs
python3 scripts/interop.py check
```

`scripts/interop.py check` 用 PDFium 逐页比对尚未保存时生成的打印校样与随后导出的 PDF。数字签名样本与只读原件比对。检查页面尺寸、渲染差异、替换文字和透明区域，并从空白起稿的校样提取新文字。首张编辑校样的渲染图为 `test-results/print-proof.png`。

独立检查用 PDFium 渲染拖放后导出的 `test-results/拖入图片.pdf`，抽查透明 PNG 的不透明、半透明和全透明区域。三处应分别显示前景色、混合色和原页面底色，输出对照图为 `test-results/drop-alpha-render.png`。

ReportLab 将一个客户名称分成三段写入页面，同时生成图片、交互文本框、复选框和旋转页，另生成一份密码保护样本。在应用中切换分段、删除并恢复原文、整体修改客户名称、撤销与重做，再保存工程、重开、导出并检查密码文件提示。最后通过 pypdf 和 PDFium 检查新旧文字、页数、页面角度、表单树、值和控件外观流。可对照 `test-results/external.png` 与独立渲染的 `test-results/independent.png`。

## 打包验证

```sh
npm run dist:mac
npm run test:packaged:mac
bash scripts/verify-mac.sh
```

macOS 检查会只读挂载磁盘映像，同时解压 ZIP，比对两份应用中的可执行文件和资源归档，并检查架构及临时签名。它从挂载目录启动应用，复验编辑、导出和工程重开。Finder 的文件打开事件在应用边界注入，覆盖模态窗口和未保存提示。

验证脚本还会用 Xcode 命令行工具编译 `tests/mac-text.m`。CoreText 使用系统字体排版一份虚构合同，应用在 DMG 中直接启动，查找跨片段客户名、中英文和金额并修改客户名。最后由 PDFKit 读取导出文档，检查完整新名称、旧名称消失以及邻近字段保留，同时输出对照图到 `test-results/apple/`。

在 Windows 上运行以下命令。

```powershell
npm run dist:win
npm run test:packaged:win
```

GitHub Actions 在临时 Windows 主机上解压 ZIP 再启动程序，检查带有中文和空格的路径、二次启动时的单实例转交，以及存在未保存更改时的保留与放弃操作。随后运行独立的安装、关联、已安装应用回归和卸载检查。`scripts/test-install.ps1` 仅用于临时 CI 环境。

若要验证已安装的版本，可将环境变量 `INKPAGE_EXECUTABLE` 设为实际可执行文件路径，再运行 `node tests/desktop.mjs` 和独立检查。测试前需运行一次 `npm run build` 生成示例。打包命令可选用 `INKPAGE_ELECTRON_DIST` 指向事先核对过校验值的 Electron 发行包目录。

## 手工复核清单

| 场景 | 操作 | 通过标准 |
| --- | --- | --- |
| 原文 | 打开内置报价单，修改「栖岸生活馆」，撤销后重做 | 位置、颜色和粗细合理，旧名字不再出现在页面搜索中 |
| 选区 | 正反方向拖选标题，复制，再高亮 | 选区和页面文字对齐，高亮可独立删除 |
| 中文与签名 | 新增中文姓名、日期，手写两笔，撤销最后一笔并插入 | 中文字形完整，笔迹可缩放，导出后位置一致 |
| 页序 | 旋转第二页，复制并拖到首位，再按 `3,1` 提取 | 页码顺序与旋转方向正确，副本上的改动不影响原页 |
| 拖放 | 从 Finder 或资源管理器把透明 PNG 拖到已打开的 PDF，在放大、滚动和旋转后再试 | 图片在指针处插入，可缩放和撤销，导出后保留透明背景 |
| 打印与取消 | 修改客户名称、添加签名和透明图片，不保存，点击「打印」或按 Mac `⌘P` / Windows `Ctrl+P`，在系统打印窗口取消 | 没有要求保存，取消后仍能撤销，未保存提醒有效，原件不变 |
| 打印与页码 | 用「文件 → 打印…」选择测试打印机，指定页码和份数，按需确认 | 输出只包含选定页面，文字、签名、图片和方向正确，无编辑控件，提交后仍可继续编辑 |
| 工程 | 插入图片，保存工程，关闭再打开 | 保留图片、笔迹、替换文字等对象，仍能修改 |
| 原件 | 取消另存、尝试覆盖原件、打开坏文件 | 编辑未丢失，输入文件未改变，错误原因可读 |
| 文件入口 | 文件菜单、拖入、系统「打开方式」、最近记录 | 中文和空格路径正确，清除只删除记录 |
| 离线 | 断网后启动，打开示例并导出 | 无需登录，字体、图片和示例可用 |

## 重制内置字体

常规构建无需这步。如需复现字体，安装 fonttools 4.69.1，从 [Google Fonts](https://github.com/google/fonts/tree/main/ofl/notosanssc) 取得 `NotoSansSC[wght].ttf`，运行 `python3 scripts/prepare-font.py 'NotoSansSC[wght].ttf'`。脚本核对源文件的 SHA-256，固定字重并对齐字形数据。更换字体或子集化库后务必运行逐字渲染测试。
