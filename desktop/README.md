# 自己的窗口

用 Electron 显示 `owo-git-agent` 服务的界面。设计见 [docs/DESIGN.md](../docs/DESIGN.md) 的 5.29 节，取舍见 [ADR-0020](../docs/adr/0020-own-window-with-electron.md)。

```bash
npm ci                    # 开发工具，不含 Electron 本身
npx install-electron      # 下载 Electron，约 120 MB
npm test                  # 规则的测试，不需要屏幕
npm run pack              # 打包到 out/shell
```

`scripts/setup.sh` 会完成打包和安装。开发时把环境变量 `OWO_GIT_AGENT_SHELL` 设成外壳程序的路径，`owo-git-agent open` 就会用它。

真实窗口的测试需要屏幕。Linux 上用脚本，它在看不见的屏幕上运行，不会弹出窗口；先构建主程序和界面：

```bash
scripts/test.sh                      # 全部，约 1 分钟
scripts/test.sh -g "there is one"    # 只跑名字里有这几个字的
```

装了 `xvfb` 就用它（CI 也是），否则用 GNOME 桌面自带的虚拟屏幕。后者有自己的临时文件夹和总线，不启动日历、账号、钥匙串等服务，用完即删。`/tmp` 在内存里时，Electron 也解包到那里，不占硬盘。

外壳由 `owo-git-agent` 启动，参数写在 `crates/app/src/desktop.rs`：

| 参数 | 作用 |
| --- | --- |
| `--link=…` | 要显示的服务地址，带登录码 |
| `--program=…` | 主程序的位置，从程序坞直接打开时用 |
| `--data=…` | 窗口自己的数据文件夹 |
| `--in-tray` | 只出现在托盘，开机自启时用 |
| `--leave` | 让已打开的窗口退出，更新时用。退出码 3 表示刚才有窗口 |

| 文件 | 内容 |
| --- | --- |
| `src/main.ts` | 启动、单实例、关闭和退出 |
| `src/window.ts` | 窗口、允许显示的地址、权限 |
| `src/load.ts` | 加载被中断时再来一次 |
| `src/tray.ts`、`src/menu.ts` | 托盘；快捷键 |
| `src/bridge.ts`、`src/preload.ts` | 页面能用的操作 |
| `src/rules.ts` | 不需要窗口就能测试的判断 |
| `src/memory.ts` | 窗口大小和程序的位置 |
| `scripts/pack.mjs` | 打包 |
| `scripts/test.sh` | 在看不见的屏幕上测试真实窗口，仅限 Linux |
