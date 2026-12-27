# Focus 0.5.0 与 Everything 1.4.1.1032

[下载 Windows x64 安装包](https://github.com/MingZhe1008/Focus/releases/download/v0.5.0/Focus-0.5.0-Setup.exe) · [原始样本](../bench/results/v0.5.0/) · [复测方法](#验证与复测) · [0.4.0 报告](Memory-0.4.0.md)

在 395 万项合成文件清单上，Focus 0.5.0 有 **521 / 540 次**在 1 毫秒内收到首屏结果。预热后查询进程的总工作集比 Everything 少 **335.78 MiB**。首次导入时 Everything 领先，启动到就绪用时 9.19 秒，Focus 用时 12.54 秒。

这份报告分开测量了查询接口和桌面窗口。**Focus 查询进程占用 44.28 MiB，含 WebView2 的桌面进程组占用 199.9 MiB**。前者测的是总工作集，后者测的是进程组专用工作集。两种口径不能相减得到界面开销。

## 同一份清单上的查询

2026 年 12 月 27 日，Windows 11 x64（10.0.26300），AMD Ryzen 5 5600H。三个进程分别加载同一份 EFU，按修改时间降序，返回命中总数和前 160 项。下表汇总预热后的每组 540 次查询。

| 项目数 | 指标 | Focus 0.5.0 | Everything 1.4.1.1032 | Focus 降幅 |
| ---: | --- | ---: | ---: | ---: |
| 3,952,524 | 首屏回包 P50 | **0.241 ms** | 116.984 ms | 99.79% |
| 3,952,524 | 首屏回包 P95 | **0.780 ms** | 188.299 ms | 99.59% |
| 3,952,524 | 查询进程总工作集 | **44.28 MiB** | 380.05 MiB | 88.3% |
| 1,010,102 | 首屏回包 P50 | **0.240 ms** | 27.870 ms | 99.14% |
| 1,010,102 | 首屏回包 P95 | **0.391 ms** | 40.213 ms | 99.03% |
| 1,010,102 | 查询进程总工作集 | **26.26 MiB** | 112.19 MiB | 76.6% |

两组共 1,080 次正式查询中，Focus 0.5.0 每次的回包耗时都低于 Everything。在 101 万项组，Focus 的 540 次回包都在 1 毫秒内完成。P50 为中位数，P95 取排序后第 ⌈0.95 × 样本数⌉ 个值。降幅和差值使用原始纳秒数和字节数计算，最后再舍入。

> **适用范围**　Focus 使用与桌面版共享 Rust 搜索线程的 `focus-query.exe`，通过 JSON 管道查询。Everything 使用独立实例的 QUERY2W 接口。计时从发出请求到收到完整首屏回包，包含各自的通信开销，不含 Python 解码和窗口绘制。两种接口和索引实现不同，结果不能直接推算 Everything 主窗口的响应速度、NTFS 实盘、拼音或其他排序方式的表现。

### 395 万项下的查询类型

各组均包含 6 轮正式样本，耗时单位为毫秒。逐字输入组把每个前缀作为独立请求，例如 `pr`、`pro`、`proj`。

| 类型 | 次数 | Focus P50 | Everything P50 | Focus P95 | Everything P95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 短词 | 96 | 0.226 | 118.227 | 0.283 | 196.240 |
| 扩展名 | 72 | 0.237 | 127.320 | 0.347 | 193.890 |
| 英文词 | 120 | 0.240 | 122.798 | 0.290 | 182.868 |
| 中文 | 72 | 0.243 | 117.408 | 0.318 | 212.204 |
| 稀有词 | 48 | 0.673 | 113.624 | 0.956 | 167.644 |
| 逐字输入 | 72 | 0.242 | 117.715 | 0.306 | 182.520 |
| 组合筛选 | 60 | 0.257 | 41.692 | 2.140 | 149.138 |

## 首次导入、内存和版本变化

0.5.0 重点调整桌面交互，沿用 0.4.0 的 Rust 查询引擎和索引格式。为避免把不同日期和负载的变化当成版本提升，本轮从 [v0.4.0 源码](https://github.com/MingZhe1008/Focus/tree/v0.4.0) 重新编译了对照引擎。以下数据均来自同轮三方测试。

### 3,952,524 个项目

| 指标 | Focus 0.4.0 | Focus 0.5.0 | Everything |
| --- | ---: | ---: | ---: |
| 启动至导入就绪（秒） | 13.05 | 12.54 | 9.19 |
| 进程峰值总工作集（MiB） | 665.04 | 665.23 | 650.02 |
| 预热后总工作集（MiB） | 45.17 | 44.28 | 380.05 |
| 预热后专用工作集（MiB） | 26.17 | 25.29 | 364.49 |
| 预热后专用提交量（MiB） | 35.25 | 33.38 | 368.70 |
| 首轮 P50 / P95（ms） | 0.249 / 1.157 | 0.251 / 1.156 | 112.975 / 148.521 |
| 预热后 P50 / P95（ms） | 0.242 / 0.769 | 0.241 / 0.780 | 116.984 / 188.299 |

[汇总与逐词统计](../bench/results/v0.5.0/4m/summary.json) · [每次查询](../bench/results/v0.5.0/4m/samples.csv) · [内存采样](../bench/results/v0.5.0/4m/memory.csv)

### 1,010,102 个项目

| 指标 | Focus 0.4.0 | Focus 0.5.0 | Everything |
| --- | ---: | ---: | ---: |
| 启动至导入就绪（秒） | 2.50 | 2.54 | 2.50 |
| 进程峰值总工作集（MiB） | 258.50 | 268.84 | 179.21 |
| 预热后总工作集（MiB） | 26.51 | 26.26 | 112.19 |
| 预热后专用工作集（MiB） | 15.73 | 15.47 | 96.62 |
| 预热后专用提交量（MiB） | 19.70 | 19.81 | 100.32 |
| 首轮 P50 / P95（ms） | 0.251 / 0.533 | 0.257 / 0.490 | 34.282 / 48.807 |
| 预热后 P50 / P95（ms） | 0.239 / 0.383 | 0.240 / 0.391 | 27.870 / 40.213 |

[汇总与逐词统计](../bench/results/v0.5.0/1m/summary.json) · [每次查询](../bench/results/v0.5.0/1m/samples.csv) · [内存采样](../bench/results/v0.5.0/1m/memory.csv)

两组首次导入都由 Everything 更早完成，峰值工作集也更低。导入耗时是每个进程各一次观测，运行前已读取清单计算 SHA-256，不代表磁盘冷启动。进程总工作集包括驻留的映射页及共享页，专用工作集只计独占的驻留页。每阶段结束后每隔 250 毫秒采样，共 7 次取中位数。峰值使用 Windows 提供的进程生命周期峰值。没有主动清空工作集。

Focus 将大块只读数组映射到临时文件。395 万项下，仅查询索引结构估算就有 505.3 MiB，另计文件名、路径和文件记录。按需映射能降低常驻工作集，仍会占用临时磁盘空间和部分系统文件缓存。工作集差值不等于整机释放的物理内存。

## Focus 桌面版

2026 年 12 月 26 日在同一台电脑上测量两个版本的桌面程序。使用 1140 × 728 窗口、100% 缩放、WebView2 159，关闭拼音。时间从输入事件提交查询算到首屏 DOM 更新，包含 Rust 查询和 WebView2 通信，不含输入法、物理按键及显示器刷新。Everything 未参加这组桌面测试。

| 项目数 | 查询间隔 | 版本 | 正式次数 | P50 | P95 | 进程组专用工作集 | 10 ms 内更新 |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 3,952,524 | 连续 | 0.4.0 | 1,080 | 1.1 ms | 5.9 ms | 193.9 MiB | 1,079 |
| 3,952,524 | 连续 | 0.5.0 | 1,080 | 1.1 ms | 6.0 ms | 199.9 MiB | 1,078 |
| 3,952,524 | 60 ms | 0.4.0 | 540 | 2.0 ms | 2.8 ms | 202.3 MiB | 540 |
| 3,952,524 | 60 ms | 0.5.0 | 540 | 2.0 ms | 3.3 ms | 203.8 MiB | 539 |
| 1,010,102 | 连续 | 0.4.0 | 540 | 1.1 ms | 5.1 ms | 182.4 MiB | 540 |
| 1,010,102 | 连续 | 0.5.0 | 540 | 1.0 ms | 5.2 ms | 186.0 MiB | 540 |

在 395 万项连续查询中，两版 P50 持平，0.5.0 的 P95 高 0.1 毫秒，进程组专用工作集增加约 6.0 MiB。间隔组在收到结果后等待 60 毫秒再提交，等待时间不计入耗时。0.5.0 在这组的 P95 高 0.5 毫秒。

两版共 16 次隔离启动，每次先预热 90 次，再按相同顺序提交 3 轮各 90 次查询。4,320 次正式查询逐次核对命中总数，均与对应清单的引擎样本一致。最后一次查询 1 秒后开始采样，每轮 7 次，每次加总 Focus 和本次 WebView2 子进程的专用工作集。按版本、数据集和输入间隔合并原始观测，再求分位数和内存中位数。各轮均保留。

[395 万项桌面样本](../bench/results/v0.5.0/4m/desktop/) · [101 万项桌面样本](../bench/results/v0.5.0/1m/desktop/) · [计时脚本](../bench/desktop.cjs) · [进程组采样](../bench/desktop_memory.py)

## 验证与复测

### 测试条件

- [生成器及测试词](../bench/corpus.py)使用虚构的目录和文件名。两份清单分别生成 3,913,000 和 1,000,000 个文件，加上隐式父目录和盘符后共 3,952,524 和 1,010,102 项。清单 SHA-256 与上次报告一致。实际索引的路径长度、目录密度和后台变化都可能影响结果。
- 每份清单 90 个用例，含 88 个不同的输入。`project` 和 `monitor` 在英文词和前缀组中重复。忽略大小写，关闭路径、正则和拼音匹配。Everything 使用独立的无盘符索引实例，脚本检查修改日期快速排序、文件大小和修改日期索引均已开启。
- [三方测试](../bench/memory_speed.py)先用一次空查询核对总项数。随后进行首轮、额外预热 1 轮、正式查询 6 轮。每轮按固定随机种子打乱测试词，每个用例在 6 轮中轮换三个进程的全部 6 种先后顺序。两组共 1,440 次非空请求核对，包含 180 次首轮、180 次预热和 1,080 次正式查询。
- 每次核对三方的命中总数和前 160 项的完整路径、大小、修改时间及顺序，少于 160 项时核对所有返回项。**1,440 次全部一致。** 未检查后续所有分页。CSV 仅记录命中数、用时与现场核对标志，离线复算无法重新构造每一条路径。
- 桌面版在隔离配置下验证过首次启动、快照恢复、中文输入法确认后单次查询、筛选错误修正、视图切换和收藏同步。窗口三次启动采样 1,394 次，客户区顶部偏移均为 0。另用 Chrome 模拟 17 组窗口与 100% 至 200% 缩放，未实测跨不同 DPI 的实体显示器拖动。
- 安装包已核对主程序、WebView2Loader.dll 与第三方声明。隔离安装测试通过了自选目录、覆盖升级、文件占用保护、迁移和卸载。安装包未签名，可下载 [SHA-256 校验文件](https://github.com/MingZhe1008/Focus/releases/download/v0.5.0/Focus-0.5.0-Setup.exe.sha256) 核对。

### 离线复算

在项目根目录运行以下命令。只需要 Python 3.10 或更新版本的标准库，不需要 Windows、Focus 或 Everything。

```powershell
python bench/verify_memory.py
```

[复核脚本](../bench/verify_memory.py)校验两组 CSV、JSON 和 16 次桌面运行的样本。它检查命中数、匹配标志、引擎顺序、分位数、工作集、输入间隔和桌面结果总数。复算历史报告时运行 `python bench/verify_memory.py bench/results/v0.4.0`。

### 在 Windows 重新测量

准备 64 位 Python、[0.4.0](https://github.com/MingZhe1008/Focus/tree/v0.4.0) 和 [0.5.0](https://github.com/MingZhe1008/Focus/tree/v0.5.0) 两份源码。各自在根目录运行 `.\package.ps1`，以生成桌面程序和 `focus-query.exe`。下例从 0.5.0 根目录运行，假定旧版源码解压在同级 `Focus-0.4.0` 目录，Everything 1.4.1.1032 x64 便携版位于 `bench-local\portable`。

```powershell
New-Item -ItemType Directory -Force -Path bench-local | Out-Null
python bench\corpus.py bench-local\large.efu 3913000
python bench\corpus.py bench-local\million.efu 1000000
$common = @('--old','..\Focus-0.4.0\dist\focus-query.exe','--new','dist\focus-query.exe',
            '--everything','bench-local\portable\Everything.exe','--rounds','6')
python bench\memory_speed.py @common --efu bench-local\large.efu --out bench-local\4m
python bench\memory_speed.py @common --efu bench-local\million.efu --out bench-local\1m --launch-order new everything old
```

桌面复测另需 Node.js、Playwright 和 WebView2。以下命令复用三方测试产生的查询序列，按本次交错顺序分别启动两个版本。连续组在收到上一页后立即提交下一条查询，间隔组加上 `--paced`。

```powershell
function Measure-FocusDesktop {
    param([string]$Size, [string[]]$Order, [switch]$Paced)
    $list = if ($Size -eq '4m') { 'bench-local\large.efu' } else { 'bench-local\million.efu' }
    $folder = "bench-local\$Size"
    $suffix = if ($Paced) { '-paced' } else { '' }
    $options = @('--memory')
    if ($Paced) { $options += '--paced' }
    New-Item -ItemType Directory -Force -Path "$folder\desktop" | Out-Null
    $count = @{old=0; new=0}
    $saved = $env:FOCUS_DESKTOP_EXE
    try {
        foreach ($version in $Order) {
            $exe = if ($version -eq 'old') { '..\Focus-0.4.0\dist\Focus.exe' } else { 'dist\Focus.exe' }
            $env:FOCUS_DESKTOP_EXE = (Resolve-Path -LiteralPath $exe).Path
            node bench\desktop.cjs $list $folder @options
            if ($LASTEXITCODE) { throw '桌面测试失败' }
            $count[$version]++
            $name = "$version$suffix-$($count[$version]).json"
            Copy-Item -LiteralPath "$folder\desktop$suffix.json" -Destination "$folder\desktop\$name"
        }
    } finally {
        $env:FOCUS_DESKTOP_EXE = $saved
    }
}
Measure-FocusDesktop -Size 1m -Order old,new,new,old
Measure-FocusDesktop -Size 4m -Order new,old,old,new,old,new,new,old
Measure-FocusDesktop -Size 4m -Order new,old,old,new -Paced
python bench\verify_memory.py bench-local
```

复测会在 `bench-local` 写入新的清单和样本。仓库中[随版本保存的数据](../bench/results/v0.5.0/)保持不变。实际数值会随硬件、系统负载和缓存状态变化。
