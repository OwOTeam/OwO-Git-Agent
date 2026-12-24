# 方案：自己的桌面外壳

状态：所有者选定 Electron，第 1 到 8 步已实现（2026-12-24），取舍见 [ADR-0020](../adr/0020-own-window-with-electron.md)。第 9、10 步以后再做。

## 要解决什么

现在的窗口借用已安装的 Chrome（`--app`）。标题栏由 Chrome 画，没有托盘、系统通知和全局快捷键，任务栏图标靠凑出相同的窗口标识才对得上。

目标：窗口由本程序自己控制，三个系统一致。界面和 Rust 服务保持不变。

不包括：去掉网页技术。那要重写约 2.8 万行界面，另行决定。

## 比较

| | Electron 45 | Tauri 2.13 |
| --- | --- | --- |
| 网页引擎 | 自带 Chromium，和现在的测试环境相同 | 用系统的：Linux 是 WebKitGTK，Windows 是 WebView2，macOS 是 WKWebView |
| 体积 | 运行包 120 到 160 MB，装好约 320 到 360 MB | 外壳本身几 MB |
| 自己画标题栏（GNOME + Wayland） | 支持，有阴影和 8 像素圆角 | 可以画，但去掉系统边框后没有阴影选项，窗口是直角 |
| 全局快捷键（Wayland） | 支持，GNOME 会询问一次 | 只支持 X11；GNOME 上注册成功但不触发 |
| 任务栏图标 | 设置 `desktopName` 即可 | 默认的名称可能对不上，要自己配菜单条目 |
| 托盘 | 有；GNOME 要扩展，Ubuntu 自带并已启用 | 同左 |
| Windows 11 贴靠布局 | 从源码看支持，官方没有明说 | 无边框窗口不支持 |
| 播放 MP4 | 支持 | 取决于系统的解码器，本机没有装 |
| 语言 | 外壳用 TypeScript | 外壳用 Rust |
| 需要 sudo | Ubuntu 上要添加一次 AppArmor 规则（原先写的“不需要”是错的，实测后更正） | Linux 要装一次开发包 |
| 维护 | 每 8 周一个大版本，每个大版本维护约半年，要跟着升级 | 大版本少；第 3 版还是测试版 |

空闲内存相近：第三方在 Windows 11 上测得 143 MB 和 142 MB，没有找到 Linux 的可靠数据。

没有选的：

- **安装成 Chrome 应用（PWA）**：没有托盘和全局快捷键，还要用户自己安装并打开开关。
- **Tauri 3 加自带的 Chromium（CEF）**：测试版，Linux 上只能走 X11，体积和 Electron 一样大。
- **直接用 `wry` 和 `tao`**：限制和 Tauri 相同，打包和更新还要自己写。

## 已经在本机验证的

Ubuntu 26.04、GNOME 50.1、Wayland、WebKitGTK 2.52.6，隔离的虚拟桌面，2026-12-24。

- 现在的玻璃界面在 WebKitGTK 里打开正常：改动、历史、分支、看板、Wiki、文件、终端、设置。用到的样式功能全部支持。
- 打开终端时有两条内联样式被安全策略拦下，截图里显示正常，原因未查。
- 滚动和 Chrome 帧数相同，但虚拟桌面本身限在约 30 帧，所以不能说明真实屏幕上一样快。
- 没有验证：经典界面、真实屏幕、Electron、Windows 和 macOS。

## 建议

选 Electron。目标是控制窗口，而 Tauri 的短板（圆角和阴影、全局快捷键、贴靠布局）正好都在这里。代价是多占约 320 MB，并且要定期升级。

外壳只做窗口的事，界面通过一个很小的接口使用它。以后 Tauri 3 成熟了可以只换外壳。

## 步骤

必须做：

- [x] 1. 外壳：找到或启动服务，确认是本程序后打开窗口；记住窗口大小和位置（Wayland 不允许设置位置）；同时只开一个。
- [x] 2. 自己的标题栏：两套界面各按自己的规范画，按钮位置跟随系统；拖动、双击最大化；浏览器里打开时不显示。
- [x] 3. 图标和名称：任务栏、菜单、Alt+Tab 都显示本程序。
- [x] 4. 安全：页面不能使用 Node；只允许本机服务的地址，其他链接交给浏览器；外壳只提供固定的几个操作。
- [x] 5. 安装和卸载：`setup.sh` 和 `setup.ps1` 一起装外壳。外壳不可用时，照旧用 Chrome 窗口或浏览器打开。
- [x] 6. 测试：外壳的启动、单实例、标题栏和退回方式；两套界面的截图；CI 在三个系统上打包。

建议做：

- [x] 7. 托盘：显示有几个项目需要处理；打开、获取全部、退出。关闭窗口时是留在托盘还是退出，第一次询问。
- [x] 8. 系统通知：有新提交、CI 失败、耗时操作完成。默认只在窗口不在前台时通知，可以分别关闭。

以后再做：

- [ ] 9. 全局快捷键：默认不设，由用户指定。
- [x] 自动更新（原来和签名一起列为第 10 步）：见 [ADR-0022](../adr/0022-update-itself-with-signed-releases.md)。
- [ ] 10. 系统认可的签名：macOS 要付费的开发者账号，Windows 要代码签名证书。签名之前，macOS 上没有系统通知。

## 风险

- Electron 有一个未解决的问题：GNOME 上隐藏再显示窗口后，拖动会错位。这影响“关闭到托盘”，做第 7 步之前先实测。
- GNOME 50.1 在应用标识不正确时会不声不响地拒绝全局快捷键，所以第 3 步要先做好。
- 安全更新跟着 Chromium 走，长期不升级会有风险。

## 来源

- Electron：[版本](https://releases.electronjs.org/releases.json)、[标题栏](https://www.electronjs.org/docs/latest/tutorial/custom-title-bar)、[不兼容的变化](https://www.electronjs.org/docs/latest/breaking-changes)、[Wayland](https://www.electronjs.org/blog/tech-talk-wayland)、[全局快捷键](https://www.electronjs.org/docs/latest/api/global-shortcut)、[拖动错位](https://github.com/electron/electron/issues/56224)
- Tauri：[开发包](https://v2.tauri.app/start/prerequisites/)、[窗口](https://v2.tauri.app/reference/config/)、[全局快捷键不触发](https://github.com/tauri-apps/plugins-workspace/issues/3267)、[贴靠布局](https://github.com/tauri-apps/tauri/issues/4531)、[CEF](https://v3.tauri.app/develop/cef/)
- 体积和内存：[Arch 的 electron44](https://archlinux.org/packages/extra/x86_64/electron44/json/)、[第三方测量](https://dawloom.com/blog/tauri-vs-electron-vs-wpf-benchmark/)
