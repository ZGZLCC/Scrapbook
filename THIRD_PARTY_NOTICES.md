# Third-party notices

Scrapbook 的代码以 MIT 发布。它依赖以下开源项目（大致按用途分组）：

| 项目 | 用途 | 许可证 |
| --- | --- | --- |
| [Tauri](https://tauri.app/) | 桌面外壳 | MIT / Apache-2.0 |
| [Wry](https://github.com/tauri-apps/wry) / [Tao](https://github.com/tauri-apps/tao) | WebView / 窗口 | MIT / Apache-2.0 |
| [Svelte](https://svelte.dev/) | 前端框架 | MIT |
| [Vite](https://vite.dev/) | 前端构建 | MIT |
| [markdown-it](https://github.com/markdown-it/markdown-it) | 正文与拼图渲染 | MIT |
| [rusqlite](https://github.com/rusqlite/rusqlite) | SQLite 绑定 | MIT |
| [SQLite](https://sqlite.org/) | 单文件数据库 | Public Domain |
| [webp](https://github.com/jaredforth/webp) / libwebp | WebP 编码 | BSD-3-Clause |
| [image](https://github.com/image-rs/image) | 图片解码 / 缩放 | MIT / Apache-2.0 |
| [serde](https://serde.rs/) / [serde_json](https://github.com/serde-rs/json) | 序列化 | MIT / Apache-2.0 |
| [chrono](https://github.com/chronotope/chrono) | 时间 | MIT / Apache-2.0 |
| [clap](https://github.com/clap-rs/clap) | 开发 CLI | MIT / Apache-2.0 |
| [kamadak-exif](https://github.com/kamadak/exif-rs) | EXIF 方向 | BSD-2-Clause |
| [rayon](https://github.com/rayon-rs/rayon) | 并行导入 | MIT / Apache-2.0 |
| [walkdir](https://github.com/BurntSushi/walkdir) | 目录遍历 | MIT / Unlicense |
| [apple-codesign](https://github.com/indygreg/apple-platform-rs) | macOS 礼品 ad-hoc 重签名 | MPL-2.0 |
| [zip](https://github.com/zip-rs/zip2) | macOS 礼品 zip | MIT |
| [plist](https://github.com/ebarnard/rust-plist) | 修改 macOS Info.plist | MIT |

外部工具：[ffmpeg](https://ffmpeg.org/)（GPL/LGPL，视构建而定）。Windows Studio 安装包内置 Gyan essentials build；macOS Studio 内置 `ffmpeg-static` b6.1.1 的 arm64 二进制。许可证随包放在 `resources/ffmpeg-LICENSE.txt`，Windows 另附 `ffmpeg-README.txt`。

## 字体

Studio 内置一套默认字体库（`packages/ui/src/fonts/`，约 8.7 MB woff2 分片），新建或首次打开数据库时写进 `.scrapbook`；阅读器安装包不带字体。全部按 SIL Open Font License 1.1 分发：

| 字体 | 来源 | 许可证 |
| --- | --- | --- |
| [Noto Serif SC](https://fonts.google.com/noto/specimen/Noto+Serif+SC) | Google Fonts / `@fontsource/noto-serif-sc` | OFL-1.1 |
| [EB Garamond](https://github.com/octaviopardo/EBGaramond12) | `@fontsource/eb-garamond` | OFL-1.1 |
| [LXGW Bright](https://github.com/lxgw/LxgwBright) | `@chinese-fonts/lxgwwenkaibright` | OFL-1.1 |
| [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) | `@fontsource-variable/jetbrains-mono` | OFL-1.1 |

许可证全文见 [packages/ui/src/fonts/LICENSE.md](./packages/ui/src/fonts/LICENSE.md)，并随 Studio / 阅读器放在 `resources/fonts-LICENSE.md`。

## 示例数据库

`fixtures/demo.scrapbook` 里的照片由 `scrapbook-cli demo` 用渐变算法生成，不包含任何第三方照片。真实测试数据（Momo 的照片）只存在于本地 `dev-data/`，不随仓库发布。
