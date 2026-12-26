# WebDAV Drive

WebDAV Drive 是一款轻量、现代化的 Windows WebDAV 网络驱动器客户端，可将任意兼容 WebDAV 的远程目录映射为 Windows 盘符。

[English](README.md)

管理窗口和托盘菜单默认跟随 Windows 显示语言。中文系统使用简体中文，其他系统使用英文。可在 **设置 → 语言** 中选择 **跟随系统**、**English** 或 **简体中文**，切换后立即生效并保留选择。

| 浅色模式 | 深色模式 |
| :---: | :---: |
| ![驱动器列表](docs/screenshots/drives-light.png) | ![深色驱动器列表](docs/screenshots/drives-dark.png) |
| ![服务器和目录映射](docs/screenshots/server-drawer.png) | ![语言与主题设置](docs/screenshots/settings-light.png) |

## 主要功能

- 一台服务器可配置多个远程目录并分别分配盘符。
- 内置 WebDAV 目录浏览器，可直接选择远程目录建立映射。
- 支持批量连接、断开、网络变化重连和睡眠唤醒恢复。
- 使用 Windows 凭据管理器保存密码，JSON 配置不写入明文密码。
- 关闭管理窗口后界面进程完全退出，托盘后台继续运行。
- 支持英文、简体中文，以及浅色、深色和跟随系统主题。
- 支持只在本次连接使用密码而不保存。

## 使用方式

从 [GitHub Releases](https://github.com/Lovest20018/webdav-drive/releases/latest) 下载安装版或便携版。

1. 运行安装程序，或解压便携版并保持两个可执行文件位于同一目录，启动 `webdav-agent.exe`。
2. 点击“添加服务器”，填写服务商提供的完整 WebDAV 根地址，例如 `https://files.example.com/dav`。
3. 输入账号密码，浏览远程目录并分配盘符。
4. 根据需要开启“随 Windows 登录自动启动”和“自动连接”。

## 运行环境

Windows 10/11 x64、Microsoft Edge WebView2 Runtime 和 Windows `WebClient` 服务。请以普通用户身份运行，以便资源管理器在同一登录会话中显示盘符。

## 从源码构建

安装 Node.js 22+、Rust stable MSVC 工具链、Visual Studio C++ 生成工具与 Windows SDK、PowerShell 7 和 Inno Setup 6，然后运行：

```powershell
pwsh -NoProfile -File build.ps1
```

发布新版时，修改 `package.json` 中的 `version` 后运行 `npm run sync-version`。打包脚本也会同步并检查版本，生成 `release/SHA256SUMS.txt`。

## 开源协议

版权所有 © 2026 Lovest20018。自 v3.2.1 起，WebDAV Drive 使用 [GNU 通用公共许可证第 3 版](LICENSE)（仅限第 3 版，`GPL-3.0-only`）。[v3.2.0](https://github.com/Lovest20018/webdav-drive/releases/tag/v3.2.0) 仍按 MIT 协议发布。
