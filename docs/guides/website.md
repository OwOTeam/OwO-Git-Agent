# 产品网站怎么改、怎么发布

设计见 [DESIGN.md 5.145](../DESIGN.md)，取舍见 [ADR-0082](../adr/0082-the-public-site.md)。

## 在本机看

```bash
npm --prefix website ci
npm --prefix website run dev      # 改了马上看到
npm --prefix website test         # 三种语言对齐、截图齐全、文件长度
npm --prefix website run build    # 和发布时一样，结果在 website/dist
```

天空按电脑的钟选，右上角的太阳或月亮可以换。看烟花：打开 `http://localhost:5173/zh/?party=10`，换成 `50`、`100` 就是中场和大场；只在本机的开发服务器上有效。

## 改什么在哪里

| 要改的 | 文件 |
| --- | --- |
| 文字 | `website/texts/zh-CN.json`、`en.json`、`de.json`，三份一起改。`|` 是标题建议换行的地方 |
| 页面的结构 | `website/template.html` |
| 镜头 | `website/src/scene/shots.ts` |
| 天空、阳光、云的颜色 | `website/src/scene/daylight.ts` |
| 角色、家具、零食 | `website/src/scene/animals.ts`、`furniture.ts`、`snacks.ts` |
| 轮播的顺序 | `website/src/show.ts` |

## 重拍截图和录像

界面变了就重拍。程序是真的，项目和对话是编的，不碰使用者的数据，也不用额度。先编译一次程序，再运行：

```bash
cd web && SITE_SHOTS=../website/public/shots node_modules/.bin/playwright test e2e/site- --project glass --workers 4 --trace off
```

三种语言、深浅两套，一共 78 张图、18 段录像和它们的封面，约 5 分钟。平时跑浏览器测试时会跳过。拍完逐张看过再提交。

## 分享图

`website/public/cover-<语言>.jpg` 是首屏的截图：1200×630，藏起导航、按钮和名牌，只留标题。首屏大改以后重拍，保持在 300 KB 以内。

## 发布

推送到 `main`、发布新版本，或者手动运行 `website.yml`，都会重新构建并发布。另外每 6 小时自动构建一次，更新保底的星标数，并记下新的里程碑；要改快慢，改 `website.yml` 里的 `cron`。仓库 60 天没有新提交时，GitHub 会停掉定时任务，要在 Actions 页重新打开。

第一次要在 GitHub 上设置（只有仓库的管理员能做）：

1. DNS 里加一条 `CNAME`：`agent.owoserver.com` → `owoteam.github.io`。
2. 仓库的 Settings → Pages：Source 选 **GitHub Actions**，Custom domain 填 `agent.owoserver.com`。用 Actions 发布时，仓库里的 `CNAME` 文件不起作用，所以没有放。
3. HTTPS 由谁负责，看 DNS 怎么设：
   - 现在这条记录走 Cloudflare 的代理，证书由 Cloudflare 提供，GitHub 那边不会签证书，**Enforce HTTPS** 也勾不上，这是正常的。要让 `http://` 自动跳到 `https://`，在 Cloudflare 的 SSL/TLS → Edge Certificates 里打开 **Always Use HTTPS**。
   - 如果改成“仅 DNS”，等 GitHub 签好证书，再勾上 **Enforce HTTPS**。

上线以后，可以在 Google Search Console 和 Bing Webmaster Tools 里添加这个域名，提交 `https://agent.owoserver.com/sitemap.xml`，会更快被收录。要用所有者自己的账号。改了标题或图片后，聊天软件会记着旧卡片，用 Facebook 的 Sharing Debugger 可以让它重新读取。
