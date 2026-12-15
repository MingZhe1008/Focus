# Windows 安装包

中文安装向导适用于 Windows 10 和 Windows 11 x64，使用当前用户权限。首次安装默认使用 `%LOCALAPPDATA%\Programs\Focus`。点击“浏览…”选择父目录，向导会自动补上 `Focus`。例如，选择 `D:\Program Files` 后，安装位置会显示为 `D:\Program Files\Focus`。如果选中的目录已命名为 `Focus`（不区分大小写），会直接使用该目录。手动输入和静默安装的 `/D=` 参数均指定完整路径，允许自定义文件夹名称。安装时会创建缺失的目录。目标位置须可写，且不能与其他程序的文件重名。

点击“安装”后，安装器会请求已安装的 Focus 正常退出并等待文件释放。如果其他程序仍占用文件，关闭占用程序后可在当前窗口点击“重试”。安装器会自动填入上次的路径。更换目录后，快捷方式和系统卸载入口会更新到新位置。可以取消勾选“创建桌面快捷方式”或“安装完成后启动 Focus”。

从 0.3.4 起，开始菜单和桌面上的快捷方式均显示为“Focus”。升级时，安装器只迁移有创建记录、指向原安装目录下 `Focus.exe` 且描述和参数未改动的“Focus 搜索”快捷方式。已有其他同名快捷方式时，安装器会保留原文件并跳过创建。取消桌面快捷方式或卸载时也会核对创建记录和目标，避免删除其他程序的快捷方式。

如需卸载，在 Windows 设置的“已安装的应用”中找到 Focus，或运行安装目录中的 `Uninstall-Focus.exe`。迁移和卸载都保留 `%LOCALAPPDATA%\FocusSearch` 中的索引、收藏与偏好设置。

安装包包含 Focus.exe、WebView2Loader.dll 和第三方声明，搜索引擎的命令行基准程序只在开发包中提供。缺少 WebView2 运行时时，安装向导会提示是否前往 [Microsoft 下载页](https://developer.microsoft.com/microsoft-edge/webview2/#download)，下载完成后需再次运行安装程序。安装包未经代码签名。

## 静默安装

安装和卸载均支持大写 `/S`，静默升级会请求旧版正常退出，完成后不会启动应用。文件仍被占用时返回退出码 32。可用 `/D=` 指定目标文件夹。该参数必须放在最后，使用绝对路径，含空格也不要加引号。在命令提示符中运行示例命令。

```cmd
.\Focus-0.3.10-Setup.exe /S /D=E:\My Apps\Focus
```

## 构建

在项目根目录先执行 `.\package.ps1`。使用 [NSIS](https://nsis.sourceforge.io/Download) 3.13 的 Unicode 编译器。可直接解压同版本的 [NSIS 便携包](https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip)，本次构建所用存档 SHA-256 为 `ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8`。

```powershell
$compiler = 'C:\Tools\nsis-3.13\bin\makensis.exe'
.\installer\verify.ps1 -Makensis $compiler
.\installer\build.ps1 -Makensis $compiler
```

将示例中的编译器路径换为实际位置。编译器在 PATH 中时可省略参数。版本取自 Cargo.toml，产物位于 `installer\out`。

验证脚本额外编译隔离测试包。测试目录和注册表键带有独立的随机标识，快捷方式放在临时文件夹内。测试覆盖文件校验、注册表、文件占用、中文和空格路径、覆盖升级、目录迁移、记住上次位置、冲突保护与卸载保留其他文件。快捷方式测试模拟旧版升级，检查桌面和开始菜单改名、取消桌面选项、同名冲突和被用户修改后的快捷方式。传入 `-InteractiveCheck -Python python` 可额外检查运行中和最小化时的升级、文件占用后原地重试、其他安装实例不受影响、向导的路径输入、文件夹选择窗口与取消操作，并从向导完成迁移安装。
