## InkPage PDF 公开预览版

一款本机处理文档的中文 PDF 编辑器。可以在报价单中修改可识别的文字、添加图片和手写签名、标注审阅意见、整理页序并导出副本。首次启动可直接打开内置三页示例。

### 0.1.3 直接打印

- 编辑完成后点击右上角的 **打印**，或使用「文件 → 打印…」。Mac 上按 `⌘P`，Windows 上按 `Ctrl+P`，无需先保存工程或导出 PDF。
- 系统打印窗口会使用当前文档的页序、旋转方向和已应用的修改，包括改字、批注、手写签名和透明图片。选择打印机、页码和份数后确认。
- 取消或提交打印都不会覆盖原件，也不会把编辑标记为已保存。打印后仍可撤销并继续修改。需要下次接着编辑时，请另行保存工程。

升级前请保存正在编辑的工程并退出旧版。重新打开后可在首页底部查看版本号。

### 选择下载文件

| 设备 | 下载 | 使用方法 |
| --- | --- | --- |
| macOS 13 及以上，Apple Silicon 或 Intel | `mac-universal.dmg` | 打开后将 InkPage PDF 拖入「应用程序」 |
| macOS 压缩包 | `mac-universal.zip` | 解压后将应用移入「应用程序」 |
| Windows x64 | `win-x64-setup.exe` | 安装到当前用户，关联 .inkpage 工程 |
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

- 保存工程会保留原始文档和可编辑对象。对外分享请另行导出 PDF，核对文字与排版。
- 修改前请确认选框和弹窗中的文字。替换时使用内置字体，字形和长度可能改变。扫描件、转曲字及部分复杂排版无法直接改字，当前没有 OCR。删除原文不能用于安全脱敏。
- 手写签名是矢量笔迹。加密文件无法直接打开，检测到数字签名时仅允许阅读和打印未修改的原件，含交互表单的文档限制页面整理。

[使用说明和开源许可](https://github.com/li1214/InkPage-PDF#readme) · [反馈问题](https://github.com/li1214/InkPage-PDF/issues)
