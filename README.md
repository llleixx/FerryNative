# FerryNative

Windows 上的轻量剪贴板与文件传输工具。Rust、Win32 和 Direct2D 绘制界面，内置基于 [PasteFerry 2.17.0](https://github.com/baiyuze/pasteferry/tree/v2.17.0) 的 Go 后台。这是独立维护的非官方客户端。

**[下载 Windows x64 安装包](https://github.com/llleixx/FerryNative/releases/latest)** · [启动与服务设置预览](docs/service.png)

![使用模拟数据离屏渲染的快捷面板](docs/picker.png)

## 安装

下载最新 Release 中的 `.msi` 文件，双击安装。可以在安装完成时启动，或从开始菜单打开 FerryNative。安装包包含运行所需的前端和后台，无需安装原版、Flutter 或开发工具。当前包未签名，下载后可对照 SHA256SUMS.txt 校验。

**从原版或旧版迁移**　先等待当前传输完成，从系统托盘退出旧程序。如果开启过原版登录自启，先在原版关闭。FerryNative 沿用 `%LOCALAPPDATA%\PasteFerry` 中的设置、设备身份和历史。不要同时运行两套后台。更改共享设置也会影响之后打开的原版。

## 启动与服务

- **登录时启动** 默认关闭。开启后，下次登录当前 Windows 账户时后台启动，主窗口保持隐藏。此开关使用当前用户的启动文件夹，不修改原版的注册表启动项。
- **快捷粘贴** 默认 Alt + V，已有自定义键位和“仅复制”设置会沿用。点“修改”并按组合键，Esc 取消。若系统提示占用，可换键或关闭占用它的程序。
- **连接方式** 新用户默认仅局域网。选择官方服务或自建服务后点击“保存连接”。跨网配对时两端要使用同一服务。自建信令地址示例为 `wss://example.org/signal`。使用原有配置时保留当前模式、自建地址、局域网发现和 STUN 偏好。
- **退出与卸载** 关闭主窗口会隐藏到托盘。完全退出请使用托盘菜单。通过 Windows 的“已安装的应用”卸载会移除程序和本应用的启动快捷方式，保留共享用户数据。

## 日常使用

| 操作 | 快捷键 |
| --- | --- |
| 呼出或关闭面板 | Alt + V 或已配置的组合键 |
| 切换分类 | Tab / Shift + Tab |
| 选择并粘贴 | ↑ / ↓，Enter |
| 选择前九项 | Alt + 1–9，支持沿用 Ctrl 数字键偏好 |
| 粘贴纯文本 / 仅复制 | Shift + Enter / Ctrl + Enter |
| 收藏 / 预览 | Ctrl + D / Alt + P |
| 关闭面板 | Esc |

新安装默认关闭剪贴板文件自动同步。手动传文件时，拖入文件或文件夹、选择在线设备并确认。安卓设备可使用官方 App 配对。文本预览使用后台摘要，图片预览展示首张本地图片。当前版本未集成资源管理器右键菜单。

## 从源码构建

Windows x64 需要 PowerShell 7.4+、Git、Python 3、Rust stable MSVC、Visual Studio C++ 工具和 Windows SDK、protoc 25+、Go 1.26.12 以及 WiX 5.0.2。将所需工具加入 PATH。在仓库根目录运行以下命令。

```powershell
./packaging/build.ps1
```

构建脚本运行测试，校验上游提交，应用 [后台补丁](packaging/pasteferry.patch)，生成 MSI、对应后台源码及校验文件。产物位于 `dist`。前端单独测试可运行 `cargo test --locked`，此时需让 rc.exe 位于 PATH 中，或将 RC 环境变量设为其完整路径。

## 许可

[AGPL-3.0-only](LICENSE)。协议和后台基于 PasteFerry，© 2026 baiyuze。后台修改涉及 Windows 启动、托盘、通知、更新与新用户默认设置。依赖许可见安装目录的 THIRD-PARTY.txt。
