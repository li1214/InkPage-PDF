# 验证指南

验收时使用生成的虚构文档。桌面回放使用专门的 `qa` 构建，文件选择对话框由预先给定的测试路径代替。编辑、渲染、读写和历史记录经过应用本身的处理逻辑。发布包用缺省特性重新编译，打包后单独检查文件打开和退出。测试版不要作为成品分发。

## 准备环境

使用 Rust 1.101.0 与 Python 3.11 以上版本。安装平台工具的要求见 [README](../README.md#源码构建)。在项目根目录执行命令。建议使用 Python 虚拟环境。

```sh
rustup component add rustfmt clippy
python -m pip install -r scripts/requirements-test.txt
```

在 macOS 上运行以下命令。若本机只提供 `python3`，用该命令替换 `python`。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
python scripts/prepare_pdfium.py aarch64-apple-darwin x86_64-apple-darwin
```

在 Windows x64 MSVC 环境运行以下命令。

```powershell
python scripts/prepare_pdfium.py x86_64-pc-windows-msvc
```

下载脚本按目标核对 wheel 的 SHA-256，只提取原生共享库和许可。库放在本地 `artifacts/pdfium/`。应用根据自身可执行文件定位库，不依赖当前工作目录。

## Rust 与桌面测试

```sh
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked -- --test-threads=1
cargo build --release --locked --features qa
```

在已登录的图形桌面上运行对应的回放命令。每次运行均新建独立的测试配置目录。若设置了 `CARGO_TARGET_DIR` 或 `CARGO_BUILD_TARGET`，请使用对应的可执行文件路径。

```sh
# macOS
python scripts/test_native.py target/release/inkpage

# Windows
python scripts/test_native.py target/release/inkpage.exe
```

| 入口 | 检查内容 |
| --- | --- |
| Rust 测试 | 页面坐标变换、工程校验、不可覆盖原件及其链接、撤销分支、逐字像素、文字片段与搜索边界、连续缩放比例和锚点、重复页独立性、签名限制和打印尺寸 |
| `editor.json` | 143 步。选文、改字、连按鼠标重新编辑、查找、七类对象、图层、未保存提醒、保存重开、提取与合并、打印快捷键 |
| `documents.json` | 139 步。独立排版的 PDF、交互式表单、透明图、多图、四向旋转与非零裁切边距、密码和只读提示 |
| `recovery.json` | 61 步。连续交替缩放和连按两次放大、新建、取消关闭、保存并返回、最近文件、复制对象、撤销、重排以及错误恢复 |
| `images.json` | 10 步。GIF、BMP、WebP、AVIF 与透明 PNG 的拖放、文件选择和导出 |
| `apple.json` | Mac 额外 42 步。原生菜单命令、打印窗口、CoreText 分段文字替换、系统剪贴板的独立文件网址拖放接口 |

回放文件在 [tests/replays](../tests/replays) 中。总计 Windows 353 步、Mac 395 步，包含操作、等待和断言。鼠标与键盘事件从 egui 输入接口进入。双击事件使用独立的输入时间戳，减少无硬件加速的测试机帧率对双击间隔的影响。Mac 还使用隔离的具名粘贴板，将文件网址交给应用注册的 AppKit 拖放接收器。测试不移动用户的鼠标。

输出留在 `test-results/desktop`。pypdf 检查页序、文字、表单值和控件外观。pypdfium2 检查渲染后的不透明、半透明和透明像素。Mac 另外使用系统 PDFKit 读取改字后的文件。原件按测试前后 SHA-256 比对。旧版工程测试 `previous_projects` 只在设置 `INKPAGE_LEGACY_FIXTURES` 时加载本机的四份历史回归样本，公共 CI 不依赖这些私有路径。

Mac 的测试版本自动取消系统打印对话框。Windows 测试版本在内存设备上绘制打印稿并检查文字区域的像素，使用打印窗口回调取消确认，不编译实际提交作业的函数。Windows 环境没有可用打印机时单独报告，并验证内存稿。实物出纸、实际色彩及不同打印机驱动需要另外验证。

## 分发包

```sh
# macOS
python scripts/package_mac.py
bash scripts/verify-mac.sh
# Windows
python scripts/package_windows.py
```

- Mac 检查主程序和 PDFium 是否都含 arm64 和 x86_64、临时签名是否有效。只读挂载 DMG、解压 ZIP，逐文件比对后从挂载盘启动应用。已生成桌面测试工程时，还通过 Launch Services 检查冷启动打开 PDF 和运行中接收工程文件。
- Windows 检查 x64 可执行文件和 DLL、压缩包内每个文件的内容。在临时 Windows 运行器上分别启动免安装版与安装版，检查中文路径、同一进程接收第二个文件、工程关联和正常退出，再执行卸载并确认保留测试文档。推送验证时还在临时机器上核对 0.1.3 安装程序的 SHA-256，安装旧版，再由新版自动识别原目录进行升级。核对旧组件清理、程序登记大小、工程关联，以及升级和卸载前后的两份测试文件摘要。为避免覆盖已有安装，安装测试脚本只在临时 CI 运行器上执行。
- 发布由 [desktop.yml](../.github/workflows/desktop.yml) 管理。仅版本标签会发布。两个系统通过后，由 Linux 作业创建预览草稿，计算四个文件的 SHA-256，核对 GitHub 返回的四个文件和清单摘要，再公开预览版。

## 性能复测

以下三组启动对比使用 0.1.3 与 0.2.0 的 Mac 通用包。其中 0.2.0 为修正连续缩放前的候选构建。两版在同一台 Mac mini M4 上交替运行，每个版本各 7 次。每次使用新配置，不打开文档。去掉各自首轮，取其余 6 次中位数。系统窗口列表每 5 毫秒轮询一次，记录进程启动至主窗口上屏的时间。它不包含加载用户文档的耗时，也不代表系统刚重启后的冷启动。

| 测量 | 0.1.3 | 0.2.0 候选版 |
| --- | ---: | ---: |
| 第一组主窗口上屏 | 763 ms | 391 ms |
| 第二组主窗口上屏 | 756 ms | 429 ms |
| 第二组上屏 2 秒后应用进程树物理内存占用 | 350 MiB | 214 MiB |
| 本机安装包复测主窗口上屏 | 692 ms | 421 ms |
| 本机安装包复测上屏 2 秒后应用进程树物理内存占用 | 361 MiB | 213 MiB |
| 应用包磁盘占用，通用版 | 506 MiB | 43 MiB |

内存读自 `proc_pid_rusage` 的 `ri_phys_footprint`，包括应用创建的辅助进程。测试只是首页静置快照，无法代表打开大文件以后的峰值。可使用两个已解压应用的路径复测。

```sh
python scripts/benchmark_launch.py "/path/to/old/InkPage PDF.app" "/path/to/new/InkPage PDF.app"
```

修正快速缩放后，在同一台 Mac mini M4 上分别测试两份 128 页文档。第一份每页一行英文。第二份是 128 张虚构的中文对账单，每页 30 行明细，共 3,840 行。使用优化构建并启用桌面回放特性。每种文档运行 8 轮，去掉首轮，取其余 7 轮各项指标的中位数。每轮核对缩放前后的页面比例、图片坐标、导出文件的页数和图片，并检查对账单第 65 页的单号。

| 操作 | 简单文字 | 中文对账单 | 计时终点 |
| --- | ---: | ---: | --- |
| 连续前进 64 页，每次等到清晰 | 8.72 ms | 9.16 ms | 每轮 64 次单页耗时的 P50 |
| 同一组单页耗时的 P95 | 11.35 ms | 24.45 ms | 每次都等到目标页的完整分辨率画面就绪 |
| 快速前进 64 次 | 574 ms | 578 ms | 第 65 页清晰，期间可跳过过期的渲染任务 |
| 快速后退 64 次 | 568 ms | 593 ms | 第 1 页清晰 |
| 交替放大缩小 20 次 | 200 ms | 200 ms | 画面清晰，最终比例与初始比例一致 |
| 连续移动图片 80 次 | 690 ms | 692 ms | 坐标向右移动 80 个 PDF 点 |
| 连续撤销 80 次 | 684 ms | 683 ms | 返回起点 |
| 连续重做 80 次 | 683 ms | 684 ms | 回到移动后的位置 |
| 导出 128 页，含一张透明图 | 34 ms | 39 ms | 文件写入完成 |

```sh
cargo build --release --locked --features qa
python scripts/benchmark_native.py target/release/inkpage --workload text --rounds 8
python scripts/benchmark_native.py target/release/inkpage --workload statements --rounds 8
python scripts/benchmark_native.py target/release/inkpage --workload scans --rounds 3
```

第三条回放命令将每张对账单转成一整页 1190 × 1684 的 JPEG，模拟扫描件。Mac 远程任务用它检查图片 PDF 的翻页、缩放、撤销和导出，耗时不与本机合并。

结果写入 `test-results/performance-*/trials.json` 和 `medians.json`。耗时包含事件回放与画面调度，取决于刷新率、显卡、机器负载和文件内容。简单文字和对账单的测量不代表扫描件或其他复杂文件的表现。

## v0.2.0 发布核验

[发布任务](https://github.com/li1214/InkPage-PDF/actions/runs/52299965402)从标签重新构建了四个安装包。[公开下载](https://github.com/li1214/InkPage-PDF/releases/tag/v0.2.0)中的文件可以用同一版本的 [SHA-256 清单](https://github.com/li1214/InkPage-PDF/releases/download/v0.2.0/SHA256SUMS.txt)核对。

- [Intel Mac，macOS 26.7.3](https://github.com/li1214/InkPage-PDF/actions/runs/52299965402/job/161744149676)通过 15 项 Rust 测试和 395 步桌面回放。通用包经过签名、双架构、DMG 与 ZIP 内容比对，并从挂载盘打开了 PDF。另在 Apple 芯片 Mac 上用开发构建复核了 4 份旧版工程。
- [Windows Server 2025 x64](https://github.com/li1214/InkPage-PDF/actions/runs/52299965402/job/161744150106)通过 15 项 Rust 测试和 353 步桌面回放。系统打印窗口按预期取消，内存设备上的文字检查通过。分别验证免安装版、全新安装和由 0.1.3 公开版直接升级。安装目录中的测试 PDF 和工程在升级、卸载后仍与原文件一致。

上述 Intel Mac 还对 39,728,189 字节的 128 页模拟扫描件运行了 3 轮回放，每轮 178 步。去掉首轮后，两轮的单页 P50 中位数为 70.05 毫秒，单页 P95 中位数为 75.67 毫秒，导出中位数为 345.21 毫秒。机器、显示环境和文件类型均与 M4 的数据不同。
