# FerryNative

[PasteFerry 隔空贴](https://github.com/baiyuze/pasteferry) 的非官方 Windows 客户端。Rust、Win32 和 Direct2D 负责界面，官方 Go 后台负责剪贴板、设备配对和文件传输。

[下载 Windows x64 版](https://github.com/llleixx/FerryNative/releases/latest) · [上游 PasteFerry 2.17.0](https://github.com/baiyuze/pasteferry/releases/tag/v2.17.0)

![快捷粘贴面板，使用示例数据离屏渲染](docs/picker.png)

## 使用

1. 在 Windows x64 安装 PasteFerry 2.17.0，启动一次并保持快捷粘贴开启。
2. 下载并解压 FerryNative 的发布包。等传输完成后，从托盘退出原版，再右键运行 `Start-Native.ps1`。脚本从原版默认安装目录复制并校验 Go 后台，在 `%LOCALAPPDATA%\FerryNative\v0.1.0` 启动两个进程。托盘菜单可退出。
3. 在其他应用中按 **Ctrl + Alt + V**，输入关键词，按 Enter 粘贴。若快捷键冲突，查看主窗口左下角的备用键。

也可以保留官方后台运行，直接打开 `FerryNative.exe` 连接它。两种启动方式都沿用原来的配对、历史与设置。关闭主窗口后快捷键仍可用。

| 快捷键 | 功能 |
| --- | --- |
| Tab / Shift + Tab | 切换分类，保留搜索词 |
| ↑ / ↓ · Enter | 选择并应用记录 |
| Alt + 1–9 | 直接选择前九条，可沿用原版的 Ctrl 数字键设置 |
| Shift + Enter / Ctrl + Enter | 粘贴纯文本 / 仅复制 |
| Ctrl + D / Alt + P | 切换收藏 / 预览 |
| Esc | 关闭浮窗 |

**手动传文件**　在“同步设置”关闭文件自动同步，拖入文件或文件夹，选择在线设备并确认。安卓设备可使用官方 App 配对。跨网服务请先在官方客户端配置。

当前版本未签名。没有资源管理器菜单和高级网络配置页。预览使用后台返回的文本摘要或第一张本地图片。历史和传输列表单次最多显示 150 条和 80 条。

## 构建

使用 Rust stable（MSVC）、Visual Studio C++ 生成工具、Windows SDK 和 PATH 中的 protoc 25 或更新版本。

```powershell
cargo test --locked
cargo build --release --locked
```

生成的 `target\release\ferry-native.exe` 可以直接连接已运行的后台。要使用独立启动脚本，将它复制到脚本旁并命名为 `FerryNative.exe`。默认测试无需连接后台。可选集成测试只用于隔离的本地测试服务，会写入测试数据。

## 许可

[AGPL-3.0-only](LICENSE)。[daemon.proto](https://github.com/baiyuze/pasteferry/blob/v2.17.0/proto/daemon.proto) 来自 PasteFerry v2.17.0，© 2026 baiyuze。发布包仅包含前端、启动脚本及说明文件。Go 后台由用户本地的官方安装提供。
