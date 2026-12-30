# 第三方内容

程序的“设置 → 关于”列出服务和网页界面的直接、间接运行依赖，也列出随程序分发的文件图标和 Electron。清单由 `scripts/third_party.py` 生成，保存在 `web/src/lib/third-party.json`。Rust 依赖的版本以 `Cargo.lock` 为准，界面和窗口依赖分别以 `web/package-lock.json`、`desktop/package-lock.json` 为准。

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
| [three.js](https://github.com/mrdoob/three.js) | 0.188.0 | MIT，Copyright © 2010-2026 three.js authors，条款同上。只随工位的立体版加载；网站也用它 |
| [Mermaid](https://github.com/mermaid-js/mermaid)（`mermaid` 和 `@mermaid-js/*`） | 13.0.0 | MIT，Copyright (c) 2014-2026 Knut Sveidqvist，条款同上；其中照着别的项目写成的部分见下文 |
| [Temml](https://github.com/ronkok/Temml) | 0.14.1 | MIT，Copyright (c) 2020 Ron Kok，条款同上；由 KaTeX 改写，Copyright (c) 2013-2020 Khan Academy and other contributors |
| [STIX Two Math](https://github.com/stipub/stixfonts)（`@fontsource/stix-two-math`） | 5.3.1 | 字体，SIL Open Font License 1.1，Copyright 2001-2021 The STIX Fonts Project Authors，全文见文末 |

网页界面使用 [React](https://github.com/facebook/react) 和 React DOM（19.3.1，MIT）。按钮等部件的图标来自 [Lucide](https://github.com/lucide-icons/lucide)（`lucide-react` 1.96.0，ISC）。

GitHub 标志的形状来自 [Octicons](https://github.com/primer/octicons)（MIT，Copyright (c) GitHub Inc.，条款同上），只用来指向 GitHub。标志本身是 GitHub 的商标。

代码编辑器使用 [CodeMirror](https://codemirror.net) 6（`@codemirror/*`）及其语法解析器 Lezer（`@lezer/*`）、`style-mod`、`w3c-keyname`、`crelt`，都是 MIT 许可，Copyright (c) 2018-2021 Marijn Haverbeke 等，条款同上。各包的版本见 `web/package-lock.json`。

MD5 由 `md-5`（MIT 或 Apache-2.0，RustCrypto）计算，GitHub 返回的 README 由 `base64`（MIT 或 Apache-2.0）解码。

磁盘的大小由 `fs4`（MIT 或 Apache-2.0）查询。

每个时区哪天改时钟由 `jiff`（MIT 或 Unlicense，此处按 MIT 使用，Copyright (c) 2015 Andrew Gallant）查询。Windows 上随程序带着 `jiff-tzdb` 里的规则，来自 IANA 的[时区数据库](https://www.iana.org/time-zones)，属于公有领域。

pnpm 和 Yarn 的锁文件、Dart 的清单由 `saphyr-parser`（MIT 或 Apache-2.0）拆开，只用它找值的那一半。

各家平台密钥的格式参考 [gitleaks](https://github.com/gitleaks/gitleaks) 的规则（MIT，Copyright (c) 2019 Zachary Rice，条款同上），写在 `crates/domain/src/secrets/known.rs`。“不是密钥”的标记由 `hmac` 和 `sha2`（MIT 或 Apache-2.0，RustCrypto）计算。

新版本的签名由 `minisign-verify`（MIT，Copyright (c) Frank Denis，条款同上）检查。

读取压缩包使用 `zip`（MIT，Copyright (c) 2014 Mathijs van de Nes）、`sevenz-rust2` 和 `lzma-rust2`（Apache-2.0）、`tar`、`flate2`、`bzip2`（MIT 或 Apache-2.0）、`encoding_rs`（Apache-2.0 或 MIT，数据部分 BSD-3-Clause）、`ruzstd`（MIT，Copyright (c) 2019 Moritz Borcherding，也用来读取 Codex 压缩过的对话记录）。各包的版本见 `Cargo.lock`。

Apache-2.0 全文：<https://www.apache.org/licenses/LICENSE-2.0>

自带窗口使用 [Electron](https://github.com/electron/electron) 45.8.2（MIT，Copyright (c) Electron contributors、2013-2020 GitHub Inc.），其中包含 Chromium、Node.js 和 FFmpeg（LGPL-2.1，作为单独的动态库）。许可文件 `LICENSE` 和 `LICENSES.chromium.html` 随 Electron 分发。

Windows 单文件安装程序由 [Inno Setup](https://jrsoftware.org/inno-setup) 7.1.1 生成，编译器只用于打包。Copyright © 1997–2026 Jordan Russell、2000–2026 Martijn Laan。许可允许商用、修改和再分发，要求保留原有版权与网站地址并标记修改。[Inno Setup 7.1.1 许可](https://github.com/jrsoftware/issrc/blob/is-7_1_1/license.txt)

Mermaid 里照着别的项目写成的部分：[d3-sankey、d3-shape、d3-array](https://github.com/d3)（BSD-3-Clause）和 [d3-hierarchy、d3-format](https://github.com/d3)（ISC），Copyright 2010-2026 Mike Bostock；[venn.js](https://github.com/upsetjs/venn.js)（MIT，Copyright (c) 2013 Ben Frederickson、2021 Samuel Gratzl）和 [fmin](https://github.com/benfred/fmin)（BSD-3-Clause，Copyright 2016 Ben Frederickson）；[ZenUML Core](https://github.com/mermaid-js/zenuml-core)（MIT，Copyright (c) 2022 Peng Xiao）；[sanitize-url](https://github.com/braintree/sanitize-url)（MIT，Copyright (c) 2017 Braintree）；[mermaid-ascii](https://github.com/AlexanderGrooff/mermaid-ascii)（MIT，Copyright (c) 2023 Alexander Grooff）。MIT 的条款同上，另外两种的全文：

```
BSD 3-Clause License

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of the author nor the names of contributors may be used to
  endorse or promote products derived from this software without specific prior
  written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

```
ISC License

Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
```

STIX Two Math 字体的许可：

```
Copyright 2001-2021 The STIX Fonts Project Authors (https://github.com/stipub/stixfonts)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```
