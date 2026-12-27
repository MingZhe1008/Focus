# Focus 0.5.0

**[下载 Windows x64 安装包](https://github.com/MingZhe1008/Focus/releases/download/v0.5.0/Focus-0.5.0-Setup.exe)** · [SHA-256 校验文件](https://github.com/MingZhe1008/Focus/releases/download/v0.5.0/Focus-0.5.0-Setup.exe.sha256) · [版本说明](https://github.com/MingZhe1008/Focus/releases/tag/v0.5.0) · [与 Everything 的实测对比](docs/Memory-0.5.0.md)

Focus 是用 Rust 编写的 Windows 本地文件搜索工具。按 `Ctrl + Alt + Space` 唤起搜索，输入文件名、拼音或扩展名，按 `Enter` 打开，按 `Ctrl + Enter` 在资源管理器中定位。索引保存在本机，运行时无需安装 Everything。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/Focus-dark.png">
  <img alt="Focus 0.5.0 在 Windows 上搜索示例项目，顶部是搜索框，左侧是分类，右侧为文件列表" src="docs/Focus.png">
</picture>

[浅色列表](docs/Focus.png) · [深色列表](docs/Focus-dark.png) · [图标视图](docs/Focus-grid.png) · [偏好设置](docs/Focus-settings.png) · [窄窗口模拟](docs/Focus-narrow.png)

0.5.0 将搜索和筛选合并到标题栏。在相同的 1140 × 728 窗口中，列表保持 36 像素行高，完整可见的结果从 14 条增至 16 条。文件类型和位置可以折叠，长文件名保留扩展名。使用中文输入法时，选词确认后才开始搜索。

## Focus 0.5.0 与 Everything 搜索实测

在同一台 Windows 11 电脑上，两款软件从同一份 **395 万项**合成 EFU 清单中搜索，按修改时间倒序取前 160 项。预热后，Focus 有 **521 / 540 次**在 1 毫秒内返回首屏，查询进程总工作集少 **335.78 MiB**。

| 395 万项 · 预热后 | Focus 0.5.0 | Everything 1.4.1.1032 | Focus 降幅 |
| --- | ---: | ---: | ---: |
| 首屏回包中位耗时（P50） | **0.241 ms** | 116.984 ms | **99.79%** |
| 首屏回包耗时（P95） | **0.780 ms** | 188.299 ms | **99.59%** |
| 查询进程总工作集 | **44.28 MiB** | 380.05 MiB | **88.3%** |

**测试范围**　Focus 使用 JSON 管道，Everything 使用 QUERY2W。计时包括各自的进程通信，不含窗口绘制。数据只适用于这组清单、排序和接口，不能直接推算桌面操作或 NTFS 实盘表现。101 万项和 395 万项两组共 **1,440 次核对全部通过**，命中数和首屏的路径、大小、修改时间、顺序均一致。

**首次导入**　395 万项清单从启动到就绪，Everything 用了 **9.19 秒**，Focus 用了 **12.54 秒**。Focus 的只读映射还会使用临时磁盘空间和系统文件缓存。

**Focus 桌面版**　同一份 395 万项清单上，连续查询从提交到首屏更新的中位耗时为 **1.1 ms**。计入 WebView2 后，进程组专用工作集为 **199.9 MiB**，比 0.4.0 增加约 6.0 MiB。上表中的 44.28 MiB 仅指独立查询进程。

[完整报告与复测方法](docs/Memory-0.5.0.md) · [原始样本](bench/results/v0.5.0/) · [离线复核脚本](bench/verify_memory.py)

## 开始使用

双击下载的安装包，或运行当前源码构建的 `Focus-0.5.0-Setup.exe`。点击“浏览…”选择 `D:\Program Files` 后，“安装位置”会自动填入 `D:\Program Files\Focus`。选中已有的 `Focus` 文件夹时不会重复添加。也可以手动输入完整路径。默认安装位置为 `%LOCALAPPDATA%\Programs\Focus`。安装后可从开始菜单启动，也可勾选创建桌面快捷方式。两处的名称均为 `Focus`。升级时安装器会核对并迁移自己创建的旧版 `Focus 搜索` 快捷方式。

点击“安装”后，安装器会请求已安装的 Focus 正常退出并等待文件释放。如果其他程序仍占用文件，关闭占用程序后可在当前窗口点击“重试”。安装向导默认沿用上次的路径，也可更换目录。迁移后快捷方式会指向新位置。用户索引、偏好与收藏保存在 `%LOCALAPPDATA%\FocusSearch`，卸载后保留。详见[安装说明](installer/README.md)。

程序使用 [Microsoft Edge WebView2 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)，无需 Node.js、本地 HTTP 服务或管理员权限。当前安装包未做代码签名。自行构建时，可以直接运行 `dist\Focus.exe`，请把构建脚本复制的 `WebView2Loader.dll` 与程序保留在同一目录。

默认扫描启动时可见的本地固定磁盘。首次扫描期间可以直接输入关键词。点击右下角的索引状态可查看已收录的项目数、无法读取的目录数或重建索引。若只想搜索一个目录，可在项目目录用 PowerShell 启动。

```powershell
.\dist\Focus.exe --root "D:\资料"
```

相同搜索范围共用一个窗口，默认全盘、指定目录和离线清单可并存。多个窗口或旧版同时运行时，只有先注册成功的窗口能使用全局快捷键。标题栏右上角依次为最小化、最大化或还原、关闭。全局快捷键仅在程序运行期间有效，注册结果见“偏好设置”。

运行和最小化期间，Windows 通知区域会保留 Focus 图标。单击可恢复并聚焦搜索，右键可选“打开 Focus”或“退出”。Windows 可能把图标收在任务栏右下角的 `^` 菜单里。退出时移除图标。

搜索框为空时，列表保持当前顺序，后台仍会索引磁盘变化。按 Ctrl + R、切换范围或调整排序可以查看最新结果。首次建库和 F5 扫描完成后自动更新一次。输入关键词后，搜索结果随文件变化更新。

界面底部显示本次查询从提交到首屏列表更新的耗时，包含 Rust、WebView2 消息传输和 DOM 更新，不含物理按键、输入法和屏幕刷新。普通输入立即搜索，中文输入法在提交选词后搜索。

### 窗口和显示

拖动标题栏空白处可移动窗口，双击可最大化或还原。点击左上角 Focus 图标或右键单击标题栏，可打开窗口菜单。在 0.5.0 中，窗口宽度不超过 715 个逻辑像素时，搜索框独占一行，侧栏收起为图标，列表、网格、详情和帮助会收进“…”菜单。点击左上角的侧栏按钮可展开文字标签。

将鼠标停在最大化按钮上，或在按钮获得键盘焦点时按 ↓，即可打开 Focus 的贴靠面板。可选择左右平分、左宽右窄、左窄右宽或三等分。点击目标位置后，Focus 依据当前显示器工作区调整窗口，点还原可回到贴靠前的位置。面板仅移动 Focus，其他应用保持原位。贴靠时最小宽度为 360 个逻辑像素，较窄的显示器上会适当加宽。

窗口从创建开始使用自绘标题栏。在获取本地设置并完成窗口控件初始化后显示。程序按显示器 DPI 设置尺寸，WebView2 跟踪显示器缩放。侧栏和文件类型图标使用 SVG，应用图标提供从 16 到 256 像素的 15 个尺寸。列表按可用宽度逐步收起位置、日期及大小列。宽度不超过 650 个逻辑像素时，详情移到列表下方。空间不足时可点击详情中的信息按钮查看完整名称、位置和修改日期。偏好设置支持浅色、深色和跟随系统。

### 离线清单

可以只读打开用于对比的 [Everything EFU 清单](https://www.voidtools.com/support/everything/file_lists/)。当前支持 UTF-8、绝对盘符路径、数字 FILETIME、十进制属性以及固定的五列顺序 `Filename,Size,Date Modified,Date Created,Attributes`。清单里的目标不会被打开，F5 会重新载入清单。

```powershell
.\dist\Focus.exe --efu ".\bench-local\million.efu"
```

## 搜索技巧

| 输入 | 行为 |
| --- | --- |
| `合同 2026` | 文件名同时包含两个词 |
| `"Project Plan"` | 保留短语内的空格 |
| `bg` 或 `baogao` | 用首字母或全拼匹配“报告” |
| `D:\ ext:jpg;png !截图` | 限定磁盘与扩展名，排除名称含“截图”的文件 |
| `*.docx \| *.pdf` | 两种通配模式任一匹配，问号匹配一个字符 |
| `folder: 项目` | 仅查名称中带“项目”的文件夹 |
| `file: size:>=20mb` | 仅查至少 20 MiB 的文件，单位按 1024 进位 |
| `path:Downloads ext:zip` | 完整路径包含 Downloads 的 ZIP 文件 |
| `regex:^IMG_\d+` | 以 IMG_ 和数字开头的名称 |

右侧“筛选”可以开启完整路径、区分大小写或整条正则表达式。整条正则模式用 Rust regex 语法，关闭其他查询运算符。普通模式下，含盘符或路径分隔符的关键词自动匹配完整路径。拼音按汉字逐字转换，至少输入两个英文字母，在区分大小写、通配符和正则模式下停用。多音字可能与预期读音不同。

### 排除文件后缀

在“筛选”或“偏好设置”中选择“排除文件后缀”。可以输入 `.git .tmp .tar.gz`，然后点“完成”。也可以用逗号或分号分隔，按回车添加。后缀不区分大小写，`tmp`、`.tmp`、`*.tmp` 是同一条规则。默认没有排除项。

- `.git` 会隐藏 `sample.git` 和 `sample.GIT`，保留 `.gitignore` 和 `sample.git.bak`。默认还会隐藏同后缀文件夹及其内容，例如 `.git\objects`。关闭“同时隐藏匹配的文件夹及其内容”即可仅过滤文件。
- 设置按当前搜索范围的配置保存，重启后继续生效。搜索框下方只显示本次搜索的匹配选项。要移除单项或清空全部，请从“筛选”或“偏好设置”重新打开“排除文件后缀”，修改后点“完成”。过滤仅改变搜索结果，文件、索引和收藏记录都会保留。
- 如果只需临时排除某些文件，可直接在普通搜索框输入 `!ext:git;tmp`。只想查看指定类型时可输入 `ext:git;tmp`。

![排除文件后缀设置](docs/Focus-exclusions.png)

## 常用操作

| 键盘或鼠标 | 操作 |
| --- | --- |
| Ctrl + R | 从当前索引刷新列表，无需重新扫描磁盘 |
| Ctrl + Alt + Space | 切换搜索窗口，需全局快捷键注册成功 |
| Ctrl + F 或 Ctrl + L | 聚焦搜索框并选中输入 |
| Ctrl + , | 打开偏好设置 |
| ↑、↓、Page Up、Page Down | 移动选择，列表聚焦后可用 Home 和 End |
| Enter 或双击 | 使用系统关联程序打开，打开可执行文件会运行它 |
| Ctrl + Enter | 在资源管理器中定位 |
| Ctrl + Shift + C | 复制完整路径 |
| Ctrl + D | 加入收藏或移出收藏 |
| Ctrl + 1、Ctrl + 2 | 列表视图、图标视图 |
| 空格 | 在结果区聚焦时显示或隐藏文件信息 |
| F1、F5 | 查看搜索示例、重新扫描 |
| Alt + ←、Alt + → | 在侧栏范围选择历史中后退、前进 |

“最近修改”按过去 7 天筛选。列表支持按名称、所在位置、修改日期和大小排序。长路径会缩写，悬停、信息面板和复制路径均可获得完整值。收藏按完整路径记录，文件移走后需要重新收藏。

## 索引范围和数据

- 仅索引名称、路径、类型、大小及修改时间，不做全文检索。默认范围不含网络盘和可移动盘。跳过回收站、System Volume Information、程序数据目录、无权限目录和目录重解析点内的项目。部分云文件夹、链接目录或名称无法转成 Unicode 的项目可能缺失。
- 本地磁盘索引跳过同时带有“隐藏”和“系统”属性的文件和文件夹（含其子项）。仅有“隐藏”或仅有“系统”属性的项目仍可搜索。规则依据 Windows 属性判断，不依赖文件名、日期或所在目录。不会修改文件属性或资源管理器设置。
- 初次运行按磁盘并行遍历。从 0.3.9 或更早版本升级时，旧索引缺少文件属性，需要一次全量核对。核对期间可搜索已收录的项目。首次请保持运行，直到索引状态显示完成，以便快照写入磁盘。安装包本身不扫描磁盘。
- 以后从快照恢复目录、排序、类型与倒排索引。正常启动不再全量枚举文件或重建整套索引。读取快照需要时间，耗时取决于磁盘和记录数。程序随后分批检查目录时间，补录退出期间的变化。如果在退出期间只修改了文件属性或内容，父目录时间可能不变。后台会轮流核对这些变化，需要立即同步时可按 F5。
- 运行时使用 [ReadDirectoryChangesW](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) 接收变化。通知溢出、主缓存无效、磁盘范围变化、首次保存未完成或手动按 F5 时，会触发全量核对或重新建库。当前版本使用目录枚举，未实现 NTFS MFT 扫描、USN 日志、系统服务或完整 Everything 语法。
- 快照 `index-v3.dat`、增量 `index-v3.delta`、核对进度 `index-v3.cursor`、偏好与收藏 `settings-v2.json` 和 WebView2 用户目录 `WebView-v3` 位于 `%LOCALAPPDATA%\FocusSearch`。指定目录使用 `scope-*` 子目录，离线清单使用 `list-*` 子目录。旧版 v1、v2 快照只读保留，旧 v3 快照在新版写入完成后替换。设置沿用 v2，在没有该文件时会尝试读取 `settings.json`。
- 索引在本机保存文件名和路径，请保护此目录。快照写入磁盘时会先生成临时文件，需要额外空间。要清除索引，可在退出相关版本后移除对应的上述三份 v3 索引文件、`index-v2.dat` 和 `index-v1.dat`，不必移除设置文件。

## 内存与索引

0.5.0 沿用 0.4.0 的索引格式。每个目录内的文件名和拼音保存在连续的 UTF-8 缓冲区，每项的定长记录占 24 字节，另计文本、路径和查询索引。大型不可变数组放在 `%LOCALAPPDATA%\FocusSearch\scratch` 下的临时文件中，以只读方式按需映射。最后一个读取者释放映射后，系统自动删除相应文件。空间或权限不足时保留内存中的数据，此时占用会增加。

临时文件需要额外磁盘空间，Windows 也会缓存已读页面。进程的专用工作集、包含驻留映射页的总工作集、系统文件缓存是不同指标。首次建库、后台重建、保存快照、大范围正则及其他全表操作会临时增加占用。详见[测试条件与结果](docs/Memory-0.5.0.md)。

## 查询加速

后台按修改时间建立有序快照，按文件名的单字符、二元组、三元组和点号前缀生成倒排索引。低频项用差分编码，高频项用位图。长词从最短的候选列表开始，只有能证明全部候选都满足条件时才跳过逐项核实。类型、盘符和扩展名的结果与文件名索引同序，可以直接合并或求交集。没有预存测试词或缓存整条查询的答案。

默认按修改时间降序时，常见单词可以直接获得总数并只取当前页。变更目录的旧记录会被排除，新记录按顺序并入当前结果。累积 512 个变更目录时在后台重建快照。重建时继续接收新变化，查询不需要等待重建。首次索引尚未就绪、正则、其他排序等情况会走通用匹配或候选过滤路径，延迟可能明显增加。

## 代码结构

| 文件 | 作用 |
| --- | --- |
| `src/index.rs` | 文件夹快照、磁盘遍历、变更监听和离线核对 |
| `src/records.rs`、`src/storage.rs` | 紧凑目录记录、只读映射和内存回退 |
| `src/cache.rs` | 二进制快照、分块校验和增量记录 |
| `src/query.rs` | 查询语法、分类、中文匹配与错误处理 |
| `src/accelerator.rs` | 压缩倒排表、拼音补充索引、长词校验和分片查询 |
| `src/ranked.rs`、`src/facets.rs` | 时间排序快照、变更目录合并和组合筛选 |
| `src/efu.rs`、`src/bin/focus-query.rs` | 只读清单与常驻 JSON Lines 查询接口 |
| `src/engine.rs` | 搜索线程、结果分段排序、分页和操作前的路径复核 |
| `src/window.rs`、`src/tray.rs` | Win32 窗口、自绘标题栏、尺寸与 DPI 适配、通知区域图标和菜单 |
| `src/main.rs` | WebView2 初始化、窗口消息、全局快捷键和系统文件操作 |
| `ui/` | HTML、CSS、JavaScript 和自绘 SVG 图标，编译时嵌入程序 |
| `build.rs` | 为支持 .res 的链接器嵌入多尺寸图标与文件版本 |
| `installer/` | 中文安装包、构建与隔离测试脚本 |
| `tools/icon.cjs` | 从 SVG 生成 ICO 和 PNG 文件 |

界面仅载入内嵌页面。文件名经转义后渲染，打开和定位请求在 Rust 端复核当前结果的序号与路径。结果以 160 行为一页，按可见范围绘制。通用排序以 1,280 行为一段，跳转时按需对目标段进行选择和排序。

## 构建与验证

在仓库根目录运行 `python bench/verify_memory.py`，即可用 Python 3.10 以上版本的标准库复算 0.5.0 公开的计时和内存数据。详见[验证范围与复测步骤](docs/Memory-0.5.0.md#验证与复测)。

常规开发建议在 Windows x64 使用 [Rust MSVC 工具链](https://rust-lang.github.io/rustup/installation/windows.html)、Visual Studio C++ 构建工具与 Windows SDK。项目根目录保留了 Cargo.lock。安装依赖后在 PowerShell 中运行

```powershell
cargo test --locked --release
.\package.ps1
```

随附的二进制使用 Rust 1.100.1 和 x86_64-pc-windows-gnu 构建。GNU 路线还需要可用的 MinGW-w64 工具及 Rust 自带的 rust-lld。打包脚本会复制对应的 x64 WebView2Loader.dll。MSVC 构建使用静态加载器。第三方声明见 THIRD-PARTY-NOTICES.txt。

如果 MinGW 在含中文的构建路径下报 `ld: cannot open output file`，可将当前 PowerShell 会话中的 Cargo 输出目录改到可写的纯英文路径，再执行打包。源码可以留在原位置。以下示例适用于临时目录路径也只含英文字符的环境。

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'focus-build'
.\package.ps1
```

Rust 测试覆盖查询语法、后缀与目录排除、跨页排序、缓存恢复、跨盘变更、百万条记录查询和加速前后的结果一致性。配置 `FOCUS_TEST_EFU` 指向合成 EFU 后，可加 `-- --include-ignored` 运行包含外部数据集的全部测试。

### 桌面功能验证

- `node bench/layout.cjs` 使用模拟文件和 Chrome 测试 17 组窗口及缩放比例，覆盖 360 到 1920 逻辑像素宽度、100% 到 200% 缩放、列表与图标切换、百万条结果末尾定位、长文件名、窄窗详情和空搜索恢复。
- `python bench/tray.py` 在独立测试目录启动新进程，查询 Windows 通知区域的图标位置，并模拟鼠标和键盘激活通知，验证最小化、恢复和退出移除图标。
- `node bench/startup.cjs` 在临时配置中执行真实 WebView2 测试，覆盖普通隐藏文件、受保护的系统文件、运行时属性切换、多后缀排除、取消、重启保留、移除和清空。脚本需要 Playwright 和 Python。设置环境变量 `FOCUS_PREVIOUS_EXE` 指向 0.3.9 的 `Focus.exe`，可以先生成旧版索引，验证升级后不再显示受保护的项目。
- `installer/verify.ps1` 在隔离的目录和注册表中验证快捷方式改名、同名冲突保护、自选路径、升级和卸载。详见[安装器说明](installer/README.md)。

### 图标构建与验证

[多尺寸效果](docs/Focus-Icon-Sizes.png) · [SVG 原稿](ui/focus.svg) · [Windows ICO](ui/focus.ico) · [1024 像素 PNG](docs/Focus-Icon.png)

调整 `ui/focus.svg` 后，运行 `node tools/icon.cjs` 生成 PNG 和 ICO。需安装 Node.js、Playwright 与 Chrome。程序编译和安装包打包使用同一份 ICO。生成正式安装包后，在项目根目录运行 `python bench/verifyicon.py`，可逐个比对程序与安装包中所有尺寸的图标资源。为 `installer\verify.ps1` 添加 `-Python python`，可额外检查隔离安装生成的卸载程序图标。已验证安装、升级、卸载和全部 15 档图标资源。

## 历史版本

[0.4.0 性能报告](docs/Memory-0.4.0.md) · [早期浅色原型](docs/Focus-Windows.png) · [早期深色原型](docs/Focus-Windows-Dark.png)

<details>
<summary>展开 0.3.0 启动验证和 0.2.0 搜索对比存档</summary>

### 0.3.0 启动和显示验证

- `bench/startup.cjs` 会创建隔离配置和测试目录，检测首次启动、重启、旧缓存升级、离线新增与改名、运行时增删，以及最大化和恢复。`bench/native_frame.py` 采样测试进程的窗口样式与客户区顶部位置。最终构建三次启动采样 1,196 次，顶部偏移均为 0，未检测到系统标题栏。第二次启动直接恢复加速结构，主快照哈希保持一致。
- `bench/layout.cjs` 使用 Chrome 模拟 10 组窗口和设备像素比，覆盖 100%、125%、150%、200%，从 480 × 320 到 1920 × 1080 逻辑像素。最大一组对应 3840 × 2160 物理像素。列表、图标视图、信息栏、折叠侧栏和弹窗通过布局检测。未实测多台物理显示器之间的拖动。
- 单独的 `large_snapshot` 测试使用 100 万合成文件名及其目录，移除模拟盘符项后共 1,010,101 条。快照 179,642,998 字节。两次刚写入后在同一进程重新加载，分别用时 639 和 709 毫秒。该计时只包含目录和加速结构恢复，操作系统缓存已预热，不含磁盘遍历与窗口初始化。

复测启动和布局需安装 Python、Node.js、Playwright 及 Chrome，Rust 专项测试使用 `bench/corpus.py` 生成的合成 EFU。请在项目根目录运行。

```powershell
node bench\startup.cjs
node bench\layout.cjs bench-local\layout
New-Item -ItemType Directory -Path bench-local -Force
python bench\corpus.py bench-local\million.efu
$env:FOCUS_TEST_EFU = (Resolve-Path bench-local\million.efu).Path
cargo test --locked --release --lib large_snapshot -- --ignored --nocapture
```

### 0.2.0 搜索对比存档

2026 年 12 月 14 日在 Windows 11、AMD Ryzen 5 5600H 上对比 Focus 0.2.0 和 Everything 1.4.1.1032。以下是两个已建好索引的常驻进程从客户端发出请求到拿到原始回包的时间，含各自的通信开销。单位为毫秒。

| 数据集 | 实测对数 | Focus P50 | Everything P50 | 中位耗时比 | Focus P95 | Everything P95 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 万个合成文件名 | 1,800 | 0.375 | 57.315 | 153.0 倍 | 1.247 | 98.584 |
| 136,155 个 Windows 组件文件名 | 1,620 | 0.387 | 6.127 | 15.8 倍 | 1.915 | 11.401 |

比值为 Everything 的中位耗时除以 Focus 的中位耗时，按舍入前的数值计算。对比范围为按修改时间降序的文件名查询、通配符、扩展名和组合条件。两端均忽略大小写，关闭匹配路径与拼音。Focus 默认开启拼音，日常使用时实际表现可能不同。3,420 次正式请求中的命中总数和前 160 项的路径、顺序、大小与修改时间逐次吻合。未核对后续所有页面。详见[交互报告](docs/Benchmark.html)。

两端使用不同的进程接口。Focus 通过管道调用桌面版的同一 Rust 查询线程，Everything 通过 QUERY2W 接口查询单独的实例并开启修改日期快速排序。对比不计两端窗口绘制，另列 Focus 的单端界面计时。百万文件组测试末进程工作集为 345.3 MB 和 117.0 MB，单次清单导入加启动分别为 6.08 秒和 4.51 秒。全盘首扫、真实磁盘变化高峰、正则、拼音及其他排序未经本轮速度对比。

### 复测 0.2.0 存档

[离线对比报告](docs/Benchmark.html) 可切换数据集、查看每个词的 P50 与 P95、按列排序、搜索和筛选。原始样本在 `bench/results`。`samples.csv` 中 `focus_ns` 和 `everything_ns` 是进程往返计时，单位为纳秒，`*_parsed_ns` 还包含 Python 解码和转换时间。`match` 等于 1 表示本次命中总数和前 160 项核对通过。

在 Windows x64 上准备 Python 3.10 或更新版本以及本地的 Everything 1.4 可执行文件。若程序未在常用路径，设置 `$env:EVERYTHING_EXE` 指向它。对比脚本通过 [Everything IPC](https://www.voidtools.com/support/everything/sdk/) 查询独立的临时实例，自动关闭该实例。常规搜索不需要安装 Everything。

```powershell
python bench\compare.py --efu bench-local\million.efu --out bench-local\synthetic
python bench\compare.py --software --everything-first --efu bench-local\windows.efu --out bench-local\windows
python bench\dashboard.py bench-local\synthetic bench-local\windows bench-local\Benchmark.html
```

首次运行时若指定的清单不存在，脚本会生成该清单。请为两组分别使用不同路径。第二组在本机枚举 System32 和 WinSxS 中可访问的可打印 ASCII 文件名，不读取文件内容，保留重复次数并替换路径和元数据。系统版本与更新状态会影响这组数据。两份清单均留在本机，不随安装包分发。报告记录 SHA-256 方便确认清单是否一致。

可选的桌面测试需要 Node.js 和可供 Node 加载的 Playwright。脚本使用独立临时配置启动 Focus，仅对这个测试进程开启本机 WebView2 调试端口。默认在收到结果后立即提交下一条。加上 --paced 后会在收到结果后额外等待 60 毫秒，等待不计入延迟。运行后重新生成报告即可显示两组首屏计时。

```powershell
node bench\desktop.cjs bench-local\million.efu bench-local\synthetic
node bench\desktop.cjs bench-local\windows.efu bench-local\windows
node bench\desktop.cjs bench-local\million.efu bench-local\synthetic --paced
node bench\desktop.cjs bench-local\windows.efu bench-local\windows --paced
python bench\dashboard.py bench-local\synthetic bench-local\windows bench-local\Benchmark.html
```

可以在项目目录运行 `python bench\verify.py bench\results\synthetic bench\results\windows`，从原始样本复核各组和各个查询的延迟统计。

</details>
