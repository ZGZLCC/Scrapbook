# Scrapbook

[![Build Scrapbook](https://github.com/ZGZLCC/Scrapbook/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/ZGZLCC/Scrapbook/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/ZGZLCC/Scrapbook)](https://github.com/ZGZLCC/Scrapbook/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

一个只属于自己的 Scrapbook：把照片、正文和样式装进一个 `.scrapbook` 文件，用阅读器翻开，也可以直接把它送给别人。

## 下载

**推荐直接下载 Releases 里打包好的版本**，不需要安装 Node、Rust 或任何编译环境：

### 👉 [下载最新版本](https://github.com/ZGZLCC/Scrapbook/releases/latest)

| 平台 | 阅读器 | 编辑器 |
| --- | --- | --- |
| Windows 10 / 11（x64） | `Scrapbook_*_x64-setup.exe` | `Scrapbook.Studio_*_x64-setup.exe` |
| macOS（Apple Silicon） | `Scrapbook_*_aarch64.dmg` | `Scrapbook.Studio_*_aarch64.dmg` |

- Windows 需要 WebView2；Windows 10 / 11 一般已经自带。安装包未做代码签名，SmartScreen 可能提示「已保护你的电脑」，点「更多信息 → 仍要运行」即可。
- macOS 目前提供 Apple Silicon（M 系列）构建。首次打开如果被 Gatekeeper 拦住，右键 App →「打开」。
- 覆盖安装直接运行新版安装包即可；检测到已安装时不会要求先卸载。如果 Scrapbook / Studio 正在运行，安装器会提示先关闭再继续。
- GitHub 下载文件名会把空格显示成点；具体版本号以 Release 页面为准。

## 这是什么

- **Scrapbook Studio**：桌面编辑器。新建页面、放照片 / 视频 / 音频、写正文、设置封面、首页照片和站点样式。
- **Scrapbook**：阅读器。打开一个 `.scrapbook` 数据库就能翻页面，不联网、不启动本地服务器。
- **`.scrapbook`**：单文件 SQLite 数据库。照片、缩略图、字体、正文和设置全在里面；复制或发送这一个文件就是分享。

```text
Scrapbook Studio ──写入──▶ .scrapbook ──读取──▶ Scrapbook
        │                       │
        └──── 导出干净副本 ──────┘
```

## 阅读器

- **首页**：整屏照片开屏，支持顺序轮播、随机轮播或固定一张；切换动画可选淡入淡出、向左滑动、直接切换，间隔和时长可调。
- **页面墙**：多列瀑布流（默认 3 列）、分页、键盘 ← → 翻页；开启开屏后，所有分页都保留模糊的照片背景。
- **封面显示**：每张页面卡片可以选择「完整图片」（不裁剪，极端比例留边）或「自动裁剪」（统一比例）。
- **页面**：居中阅读栏，文字和照片组交替；支持 `#` 标题、`:::collage` 照片组、`!!折叠!!`、`==彩虹==`、`::quote` 等 Momo 风格语法。
- **翻页**：打开页面、上一篇 / 下一篇都带淡入 + 位移转场；新页面从顶部开始，不会从底部滚上去；底部「更早 / 更新」的左右位置跟随页面墙的排序方向。
- **灯箱**：缩放、拖拽、左右键、循环、计数。
- **主题**：支持跟随系统、亮色、暗色；选择在 Studio 里做，阅读器只读数据库，跟随系统时实时响应系统切换。
- **字体**：正文 / 标题 / 界面小字 / 代码四类都从数据库读取；没有选择时使用系统字体。
- **背景音乐**：音乐存在数据库里，和数据库一起分享；在 Studio 里选择顺序 / 随机 / 固定播放（默认随机）。有音乐时顶栏右上角出现播放 / 暂停按钮，播放中循环不断，只有手动暂停才停；没有添加音乐时不显示按钮。
- **日常**：最近打开、拖拽 `.scrapbook` 进窗口、安装版双击文件关联；界面不显示滚动条，滚轮 / 触控板 / 键盘照常滚动。

## Scrapbook Studio

- 页面列表、搜索、新建、删除。
- 侧栏可以随时新建数据库，不必退出 Studio。
- 页面编辑：标题、日期、描述、封面、草稿、置顶。
- 正文 Markdown 编辑器 + 工具栏 + 右侧实时预览。
- 照片库：添加照片 / 视频 / 音频、设为封面、删除、勾选后插入单张或 2·3·4 列照片组；导入时可选择保留原文件。
- 首页照片：添加、删除、排序；开屏轮播从这里取图。
- 站点设置：身份、开屏、页面墙（列数 / 间距 / 圆角 / 每页数量 / 排序 / 封面显示 / 分页 / 显示项）、页面（照片间距 / 圆角 / 悬停效果）、图片查看器、观感（主题 / LQIP / 入场动画）、字体、背景音乐。
- 字体：导入 TTF / OTF / WOFF / WOFF2；四类用途分别选择；也可以删除字体或补全默认字体。
- 背景音乐：添加 MP3 / M4A / AAC / WAV / FLAC / OGG 等音频（压缩成 AAC 存进数据库）、删除、选择顺序 / 随机 / 固定播放；不添加就不显示音乐按钮。
- 导出数据库：用 `VACUUM INTO` 生成干净的单文件副本，可选压缩版或包含原文件。
- **礼品模式**：把阅读器、当前数据库和图标打包成 Windows 单文件 exe 或 macOS zip；图标默认用应用当前图标，也可以导入 JPG / PNG / WebP 自动裁成方形并生成 ICO / ICNS。

## 数据与隐私

- `.scrapbook` 是普通 SQLite 数据库（`application_id = SCRA`，`user_version = 4`），主要表：`settings`、`albums`（页面）、`photos`、`blobs`、`home_photos`、`fonts`、`font_faces`、`music`。
- 图片按 SHA-256 去重，相同照片跨页面只存一份；图片保存 full / thumb / preview 三份 WebP，视频 / 音频也带缩略图和封面，缩略图和 32px 占位图都在数据库里。
- 阅读器通过 Tauri 自定义协议从数据库直接读图片和字体：Windows 是 `http://sb.localhost/...`，macOS 是 `sb://localhost/...`。
- 阅读器不联网、不上传、不启动本地服务器。
- 数据库没有绝对路径，Windows / macOS 之间可以互相打开；发给谁，谁就能看（也能用 Studio 修改），这是分享的语义。
- 仓库里的 `fixtures/demo.scrapbook` 是脚本生成的占位图；真实照片和测试数据库只在本地 `dev-data/`，不会提交。

## 从源码构建

需要 **Node ≥ 22**、**pnpm 12**、**Rust stable**；Windows 还需要 WebView2。

```bash
pnpm install
pnpm app:viewer     # 开发阅读器（Tauri 窗口）
pnpm app:studio     # 开发编辑器
pnpm dev:viewer     # 只起前端（浏览器里看布局）
pnpm dev:studio
```

打包安装包：

```bash
pnpm app:build:viewer   # -> target/release/bundle/nsis/Scrapbook_*_setup.exe
pnpm app:build:studio   # -> target/release/bundle/nsis/Scrapbook Studio_*_setup.exe
```

只出可执行文件、不打安装包：

```bash
pnpm app:build:viewer:portable
pnpm app:build:studio:portable
```

macOS 安装包必须在 macOS 上构建；仓库的 [Build Scrapbook](./.github/workflows/build.yml) 会在 push 到 `main` 或打 `v*` tag 时生成 Windows 安装包和 Apple Silicon dmg。

### ffmpeg

- Windows Studio 安装包内置 `resources/ffmpeg.exe`；macOS Studio 内置 `resources/ffmpeg`（arm64）。
- 源码构建时 `pnpm app:build:studio` 会先运行 `pnpm ffmpeg:prepare`：Windows 优先复制 PATH 里的 `ffmpeg.exe`，macOS 下载 arm64 二进制。二进制不进 git。
- macOS 上如果内置 ffmpeg 不带 HEIC 解码，会自动退回系统 `sips`；随包附带 `ffmpeg-LICENSE.txt` 和 `ffmpeg-README.txt`。

### 开发用 CLI

```bash
cargo run -p scrapbook-cli -- demo fixtures/demo.scrapbook
cargo run -p scrapbook-cli -- inspect dev-data/momo.scrapbook
cargo run --release -p scrapbook-cli -- import \
  --momo "D:\\path\\to\\Momo" \
  --out "dev-data\\momo.scrapbook" \
  --force
```

`import` 用来把 Momo 的 `src/content/blog` 一次性导入测试数据库；`inspect` 查看数据库里的页面 / 照片统计；`demo` 生成 `fixtures/demo.scrapbook`。

## 目录

```text
apps/
  viewer/         阅读器（Svelte + Tauri）
  studio/         编辑器（Svelte + Tauri）
packages/
  ui/             共享界面：页面墙、页面、灯箱、正文渲染器、样式、字体库
  shared/         共享类型与格式化函数
crates/
  scrapbook-core/ SQLite schema、Momo 导入、图片管线、导出
  scrapbook-cli/  开发工具（demo / inspect / import / export）
fixtures/
  demo.scrapbook  占位图示例数据库
.github/workflows  Windows + macOS 构建
```

## 字体

Studio 自带一套默认字体库，新建数据库或首次打开没有字体的旧库时会写进 `.scrapbook`；阅读器安装包不带字体，只从数据库读取。

| 字体 | 默认用途 | 许可证 |
| --- | --- | --- |
| Noto Serif SC | 正文衬线 | OFL-1.1 |
| EB Garamond | 标题、页脚 | OFL-1.1 |
| LXGW Bright Medium | 界面无衬线、图注 | OFL-1.1 |
| JetBrains Mono | 代码、数字 | OFL-1.1 |

- 默认字体库在 `packages/ui/src/fonts/`，按 unicode-range 分片；产物已提交，日常构建不需要 Python 或联网。
- 「站点设置 → 字体」可以把正文 / 标题 / 界面小字 / 代码分别指向不同字体，也可以选「系统默认」（数据库里不嵌字体）。
- 导入的 TTF / OTF / WOFF / WOFF2 原样存进 `.scrapbook`；字体文件随数据库分发。
- 许可证全文见 [packages/ui/src/fonts/LICENSE.md](./packages/ui/src/fonts/LICENSE.md)，并随 Studio / 阅读器放在 `resources/fonts-LICENSE.md`。

## 第三方

代码以 MIT 发布；第三方组件和字体许可见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。

## License

[MIT](./LICENSE)
