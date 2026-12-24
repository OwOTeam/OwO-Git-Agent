# 检查更新、自动更新和开机自启

状态：第 1、3、4、5、6 条已完成（2026-12-24），在分支 `feature/updates`。取舍见 [ADR-0022](../adr/0022-update-itself-with-signed-releases.md)，设计见 [DESIGN.md](../DESIGN.md) 5.37。第 2 条等所有者决定；第一次发版前要先生成签名密钥（`scripts/sign_release.sh --new-key`）。

## 动工之前的状况

- 仓库是公开的，不登录也能查询版本，每个 IP 每小时 60 次。
- 还没有发布过版本，也没有标签。`release.yml` 会在三个系统上构建并生成草稿，但它先要求 CI 通过。
- CI 在 `main` 上的三次推送全部失败（最近一次是 `473f7c2`）。macOS 那项通过，其中包括打包窗口、安装和卸载。失败的三处：

| 任务 | 原因 |
| --- | --- |
| 检查密钥 | `gitleaks-action` 对组织的仓库要求许可证。`gitleaks` 程序本身是 MIT 许可，可以直接运行 |
| Windows | `installs_updates_and_removes` 比较路径时写死了 `/`，在 Windows 上是 `\`。是测试写错了，不是安装出错 |
| Linux | 9 个浏览器测试失败，308 个通过。多数是检查排版的，可能与服务器上的字体有关，**还没有查清** |

## 先要有的

- [x] 1. 修好 CI 的三处失败。不修，发版流程走不到构建。
- [ ] 2. 发布第一个版本。何时发布、版本号是多少，由所有者决定。

## 推荐做

- [x] 3. **检查更新**：启动后和之后每天一次，向 GitHub 询问最新的正式版本，不带账号和任何使用信息。有新版本时在设置和托盘里提示，附更新内容。同一个版本只提醒一次。
- [x] 4. **一键更新**：点“更新”后下载、校验、替换、重启，设置和项目都保留。
  - 校验：程序里存一个公钥，只接受对应私钥签过名的版本。只核对同一个页面上的校验和不够，能换文件的人也能换校验和。
  - 时机：有 Git 操作、AI 回答或终端在运行时先等着，并说明在等什么。
  - 退回：保留上一个版本，并先备份设置。新版本 10 秒内没有正常启动就换回去。旧版本遇到不认识的设置会拒绝读取，所以设置要一起退回。
  - 只升级，不降级。自己从源码构建的版本比发布的新时，不提示。
- [x] 5. **开机自启**：在“设置 → 通用”里打开，默认关闭。登录后只出现在托盘，不弹窗口。没有安装窗口时只启动服务。卸载时一起删掉。

  | 系统 | 做法 |
  | --- | --- |
  | Linux | `~/.config/autostart/owo-git-agent.desktop` |
  | Windows | 注册表 `HKEY_CURRENT_USER` 的 `Run`，不需要管理员权限 |
  | macOS | `~/Library/LaunchAgents`。Electron 自带的方法在没有签名时可能不生效，而且不报错 |

- [x] 6. **更新方式**：设置里三选一。“自动安装”在没有任务运行时悄悄换好，下次打开就是新版。

做的时候和原计划不同的地方：

- 新版本有 30 秒来启动，不是 10 秒。电脑很忙时 10 秒不够，会误判。
- Windows 的自启用“启动”文件夹里的快捷方式，不写注册表。它在任务管理器里照样能关，卸载时也只是删一个文件。

## 以后再做

- [ ] 7. 窗口没有变化时只下载主程序。整包约 120 MB，主程序解压后只有 37 MB。
- [ ] 8. macOS 的自动安装。没有付费的开发者签名时只提示并打开下载页面。

## 要所有者决定的

已按推荐执行：A ①，B ①。

| 问题 | 选项 | 推荐 |
| --- | --- | --- |
| A. 更新方式默认选哪个 | ① 有新版本时告诉我 ② 自动安装 ③ 不检查 | ①。会替换程序的事先问一次；想省事的人可以自己改成 ② |
| B. 签名的私钥放哪里 | ① 所有者的电脑，发布前在本机运行一个脚本签名 ② GitHub 的机密，全自动 | ①。即使 GitHub 账号被盗，也发不出能自动安装的假版本。代价是每次发布多一步，而且私钥要备份，丢了就得让用户手动装一次新版 |

另外建议在仓库设置里打开“不可变的发布”（Immutable releases），这样发布后标签和文件都不能再换。这个开关只有所有者能改。

## 还没有验证

- Windows 上替换正在运行的窗口程序。测试已写好，由 CI 在 Windows 上运行，推送之后才有结果。
- 三个系统上真实的登录自启。CI 只能检查写入的内容。
- 用真的 `minisign` 签一次发布。脚本只检查过语法，本机没有装 `minisign`。

## 来源

- [Electron 的自动更新](https://www.electronjs.org/docs/latest/api/auto-updater)：不支持 Linux，macOS 必须签名，所以自己做
- [Electron 的登录启动](https://www.electronjs.org/docs/latest/api/app)：只支持 macOS 和 Windows
- [Tauri 的更新](https://v2.tauri.app/plugin/updater/)：签名校验不能关闭，这里采用同样的原则
- [不可变的发布](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)、[查询最新版本](https://docs.github.com/en/rest/releases/releases)、[次数限制](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api)
- [Windows 的 Run](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)
