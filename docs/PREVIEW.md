## InkPage PDF 0.2.0 · 原生桌面公开预览版

InkPage PDF 是一款离线中文 PDF 编辑器。打开内置的三页报价单就能试用改字、图片、手写签名、页面整理和直接打印。

### 这次更新

- 使用 Rust 和 egui 重写桌面界面与编辑逻辑，直接调用原生 PDFium。Mac 通用版应用从约 506 MiB 缩至约 43 MiB，两个平台都无需另装浏览器运行时。
- 优先绘制正在查看的页面，预载相邻页。连续翻页会跳过不再需要的绘制任务。编辑记录共用未改动的数据，最多撤销 80 步。
- 继续支持打开 0.1.3 的 `.inkpage` 工程。透明 PNG 可以拖到指定位置，支持旋转页面和批量插图。改完文字后可直接双击再次编辑。连续放大和缩小会按输入顺序计算比例。
- 点击「打印」或按 `⌘P` / `Ctrl+P`，将当前编辑稿送入系统打印窗口。取消打印后可继续修改、撤销。打印本身不会保存工程。
- 在 Mac mini M4 上交替运行旧版和原生候选版，主窗口出现时间的中位数从约 0.69 秒降至 0.42 秒。页面复杂度、显示器和显卡会影响实际表现。[查看测量说明](https://github.com/li1214/InkPage-PDF/blob/v0.2.0/docs/TESTING.md#性能复测)

升级前请先保存工程并退出正在运行的旧版。Mac 用户可在原位置替换应用。Windows 安装版关联工程文件，保留原来的默认 PDF 阅读器。首次打开旧工程时请核对排版，再另存副本。

### 选择下载文件

| 设备 | 下载 | 使用方法 |
| --- | --- | --- |
| macOS 13 及以上，Apple Silicon 或 Intel | `mac-universal.dmg` | 打开后将 InkPage PDF 拖入「应用程序」 |
| macOS 压缩包 | `mac-universal.zip` | 解压后将应用移入「应用程序」 |
| Windows x64，支持 Direct3D 12 | `win-x64-setup.exe` | 安装到当前用户，关联 .inkpage 工程 |
| Windows x64 免安装版 | `win-x64.zip` | 完整解压，运行目录中的 InkPage PDF.exe |

请从本仓库下载。Mac 版采用临时签名，未经 Apple 开发者 ID 签名及公证。Windows 版未使用代码签名证书。系统可能提示无法验证开发者或发布者。

### 文件校验

下载同一版本的 `SHA256SUMS.txt`。在下载目录运行下列命令，将所选文件的 SHA-256 与清单中同名文件一行比对。不一致时请勿运行。

**macOS 终端**

```sh
shasum -a 256 InkPage-PDF-*-mac-universal.dmg
```

**Windows PowerShell**

```powershell
Get-FileHash -Algorithm SHA256 .\InkPage-PDF-*-win-x64-setup.exe
```

### 使用提示

- 打印测试覆盖生成内存稿和取消，不包含实体打印机出纸、纸张颜色与驱动兼容性。Windows 使用系统 GDI 逐页输出，最高 300 dpi。
- 保存工程会保留原始文档和可编辑对象。对外分享请另行导出 PDF，核对文字与排版。
- 修改前请确认选框和弹窗中的文字。替换时使用内置字体，字形和长度可能改变。扫描件、转曲字及部分复杂排版无法直接改字，当前没有 OCR。删除原文不能用于安全脱敏。
- 手写签名是矢量笔迹。加密文件无法直接打开，检测到数字签名时仅允许阅读和打印未修改的原件，含交互表单的文档限制页面整理。

[使用说明和开源许可](https://github.com/li1214/InkPage-PDF#readme) · [反馈问题](https://github.com/li1214/InkPage-PDF/issues)
