# 第三方内容

全部组件的名称、版本、许可和仓库地址在程序的“设置 → 关于”里，由 `scripts/third_party.py` 生成。这里是版权声明和需要另外说明的内容。

随程序分发的文件图标来自 [material-icon-theme](https://github.com/material-extensions/vscode-material-icon-theme) 5.41.0，许可如下：

```
The MIT License (MIT)
Copyright (c) 2025 Material Extensions

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

预览、编辑和终端使用下列组件，随界面一起分发：

| 组件 | 版本 | 许可 |
| --- | --- | --- |
| [marked](https://github.com/markedjs/marked) | 18.4.4 | MIT，Copyright (c) 2018+ MarkedJS、2011-2018 Christopher Jeffrey，条款同上；其中 Markdown 的原始代码为 BSD 类许可，Copyright (c) 2004 John Gruber |
| [DOMPurify](https://github.com/cure53/DOMPurify) | 3.5.2 | Apache-2.0 或 MPL-2.0，此处按 Apache-2.0 使用 |
| [maxGraph](https://github.com/maxGraph/maxGraph) | 0.25.3 | Apache-2.0 |
| [PDF.js](https://github.com/mozilla/pdf.js) | 6.5.438 | Apache-2.0；附带的字体和图片解码器各有许可，文件在程序的 `pdf/` 目录里 |
| [lowlight](https://github.com/wooorm/lowlight) | 3.3.0 | MIT，Copyright (c) Titus Wormer，条款同上 |
| [highlight.js](https://github.com/highlightjs/highlight.js) | 11.11.2 | BSD-3-Clause，Copyright (c) 2006 Ivan Sagalaev |
| [xterm.js](https://github.com/xtermjs/xterm.js) 和 addon-fit | 6.0.0、0.11.0 | MIT，Copyright (c) 2017-2022 The xterm.js authors、2014-2016 SourceLair、2012-2013 Christopher Jeffrey，条款同上 |

GitHub 标志的形状来自 [Octicons](https://github.com/primer/octicons)（MIT，Copyright (c) GitHub Inc.，条款同上），只用来指向 GitHub。标志本身是 GitHub 的商标。

代码编辑器使用 [CodeMirror](https://codemirror.net) 6（`@codemirror/*`）及其语法解析器 Lezer（`@lezer/*`）、`style-mod`、`w3c-keyname`、`crelt`，都是 MIT 许可，Copyright (c) 2018-2021 Marijn Haverbeke 等，条款同上。各包的版本见 `web/package-lock.json`。

MD5 由 `md-5`（MIT 或 Apache-2.0，RustCrypto）计算，GitHub 返回的 README 由 `base64`（MIT 或 Apache-2.0）解码。

磁盘的大小由 `fs4`（MIT 或 Apache-2.0）查询。

各家平台密钥的格式参考 [gitleaks](https://github.com/gitleaks/gitleaks) 的规则（MIT，Copyright (c) 2019 Zachary Rice，条款同上），写在 `crates/domain/src/secrets/known.rs`。“不是密钥”的标记由 `hmac` 和 `sha2`（MIT 或 Apache-2.0，RustCrypto）计算。

新版本的签名由 `minisign-verify`（MIT，Copyright (c) Frank Denis，条款同上）检查。

读取压缩包使用 `zip`（MIT，Copyright (c) 2014 Mathijs van de Nes）、`sevenz-rust2` 和 `lzma-rust2`（Apache-2.0）、`tar`、`flate2`、`bzip2`（MIT 或 Apache-2.0）、`encoding_rs`（Apache-2.0 或 MIT，数据部分 BSD-3-Clause）、`ruzstd`（MIT，Copyright (c) 2019 Moritz Borcherding，也用来读取 Codex 压缩过的对话记录）。各包的版本见 `Cargo.lock`。

Apache-2.0 全文：<https://www.apache.org/licenses/LICENSE-2.0>

自己的窗口是 [Electron](https://github.com/electron/electron) 45.8.2（MIT，Copyright (c) Electron contributors、2013-2020 GitHub Inc.），其中包含 Chromium、Node.js 和 FFmpeg（LGPL-2.1，作为单独的动态库）。它们的许可全文随窗口一起安装：`LICENSE` 和 `LICENSES.chromium.html`。
