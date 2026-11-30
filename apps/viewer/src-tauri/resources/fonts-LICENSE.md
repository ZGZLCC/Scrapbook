# 内置字体许可证

Scrapbook 的默认字体全部来自 Momo 使用的开源字体包，按 SIL Open Font License 1.1（OFL-1.1）分发，
可以随软件一起打包、嵌入和再分发。字体文件为 woff2（UTF-8 Web 字体），并按 unicode-range 分片：

- Studio 安装包自带这份字体库；新建 / 首次打开数据库时会把它们写进 `.scrapbook`，所以字体也会随数据库一起分发。
- 阅读器安装包不带字体文件，只从数据库里读取；本许可证随 Studio 和阅读器放在 `resources/fonts-LICENSE.md`。
- 用户导入的字体由用户自行确认许可证；Scrapbook 只负责把文件存进数据库。

| 字体 | 用途 | 版本 / 来源 | 分片 |
| --- | --- | --- | --- |
| Noto Serif SC | 正文衬线 | Google Fonts，经 `@fontsource/noto-serif-sc` 5.2.9 | 400 / 700 全部 CJK 分片 |
| EB Garamond | 标题、页脚 display | `@fontsource/eb-garamond` 5.2.7 | 400 / 700，latin + latin-ext |
| LXGW Bright Medium | 界面无衬线 | LXGW Bright 5.526，经 `@chinese-fonts/lxgwwenkaibright` 2.0.0 | 仅覆盖 GB2312 的分片 |
| JetBrains Mono Variable | 代码、数字 | `@fontsource-variable/jetbrains-mono` 5.2.8 | latin，可变字重 |

这些文件由 `script/fonts/build-ui-fonts.py` 生成。分片与格式转换属于 OFL 允许的修改；字体名称未改动，
仅用于本软件内的文字排版。

## 版权声明

- Noto Serif SC：Copyright 2017-2022 Adobe (http://www.adobe.com/)，Copyright Google Inc.
- EB Garamond：Copyright 2017 The EB Garamond Project Authors (https://github.com/octaviopardo/EBGaramond12)
- LXGW Bright：Copyright 2021-2025 LXGW (https://github.com/lxgw/LxgwBright)；包含
  Copyright (c) 2015 Ysabeau Project Authors (https://github.com/CatharsisFonts/Ysabeau)、
  Copyright 2020 The Klee Project Authors (https://github.com/fontworks-fonts/Klee) 的部分字形。
- JetBrains Mono：Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)

## SIL Open Font License 1.1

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
