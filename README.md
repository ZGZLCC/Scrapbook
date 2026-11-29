# Scrapbook

一个只属于自己的相册软件。

- **Scrapbook Studio**：桌面 CMS，用来整理相册、照片、正文、首页照片和样式。
- **Scrapbook**：阅读器，打开一个 `.scrapbook` 数据库就能翻相册。
- **`.scrapbook`**：单文件 SQLite 数据库，照片、正文、设置全在里面；复制给别人就能分享。

两个应用都是 **Tauri 2 + Rust + Svelte 5**。安装包约 3 MB，打开不需要 Node、Python 或编译器。内容不再编译进 exe，所以同一个人可以看很多本相册，做好的相册也可以单独发给别人。

> 视觉与版式沿用 Change 的亮色相册风格；开发期的真实测试数据来自 Momo 博客，但**不会**提交进这个仓库。

## 它是怎么工作的

```
Scrapbook Studio  ──写入──▶  book.scrapbook  ──读取──▶  Scrapbook
       │                         │
       └──── 导出副本 ────────────┘
```

- 创作：装 Studio（带实时预览），新建数据库、放照片/视频/音频、写正文，导出 `.scrapbook`。
- 阅读：装 Scrapbook，双击 `.scrapbook`（安装包会注册文件关联），或从「打开数据库」里选。
- 分享：只发 `.scrapbook` 文件。对方有 Scrapbook 就能看；不需要 Studio。
- 换电脑：数据库里没有绝对路径，Windows / macOS 都能打开。

Studio 里没有「编译成品」按钮——成品就是阅读器，内容就是数据库。这是刻意的：用户不用装构建环境，内容也能随时更新。

## 快速开始

### Windows

在 Releases 里下载：

- `Scrapbook_*_x64-setup.exe`：阅读器
- `Scrapbook Studio_*_x64-setup.exe`：编辑器

安装后：

1. 打开 **Scrapbook Studio**；
2. 「新建数据库」，选一个保存位置（例如 `我的相册.scrapbook`）；
3. 新建相册、添加照片、写正文；
4. 点「导出数据库」，选择「压缩版」或「包含原文件」，得到一份干净的 `.scrapbook`；
5. 双击它，或用 **Scrapbook** 打开。
6. 想送一整本相册：Studio 侧栏点「制作礼品包」，选 Windows 或 macOS 格式；图标可以用封面或导入图片。

Windows 需要 WebView2。Windows 10/11 一般已自带；如果启动报缺少 WebView2，安装微软的 Evergreen Runtime 即可。

### macOS

macOS 包在 GitHub Actions 里构建，**只支持 Apple Silicon（M 系列）**，产物是 `.dmg`：

1. 仓库 Actions → **Build Scrapbook** → Run workflow；
2. 下载 `scrapbook-macos-arm64` artifact，解压得到两个 dmg（阅读器和 Studio）；
3. 打开 dmg，把 App 拖进「应用程序」。

Intel Mac 不提供构建；如果以后需要，再加一个 `x86_64-apple-darwin` 的单独 dmg。

项目默认 ad-hoc 签名，没有 Apple 开发者账号。首次打开如果被 Gatekeeper 拦住：右键 App →「打开」→ 再确认一次。

## 礼品模式

Studio 侧栏「制作礼品包」可以把当前数据库、阅读器和图标打包成两种格式：

| 格式 | 产物 | 适用 |
| --- | --- | --- |
| Windows | 单个 `<名字>.exe` | 发给 Windows 用户，双击即看 |
| macOS | `<名字>.zip`，里面是改好名字/图标的 `.app` | 发给 macOS 用户，解压后右键打开一次 |

- **图标**：默认用数据库封面；也可以导入 JPG / PNG / WebP，自动裁成方形并生成 Windows ICO / macOS ICNS。
- **名字**：Windows 是 exe 文件名 + 窗口标题；macOS 会同时改 `.app` 文件名、`Info.plist` 里的应用名和 Bundle ID。
- **Windows 单文件**：数据库追加在 exe 后面，第一次打开解到本机缓存（约等于数据库大小），之后复用；运行后的窗口/任务栏图标用封面。
- **macOS zip**：数据库放进 `.app/Contents/Resources/gift.scrapbook`，改完图标后做 ad-hoc 重新签名，再打 zip。对方解压后右键 App →「打开」，之后可以正常双击。
- 两个系统都可以选两种格式。生成 macOS 礼品需要一份 macOS 版 `Scrapbook.app` 作为模板：在 Mac 上会自动找 `/Applications/Scrapbook.app`；在 Windows 上首次选择 macOS 构建产物里的 `.app`（或包含它的 zip）即可，路径会记住。
- 生成 Windows 礼品需要一份 `scrapbook-viewer.exe` 模板：Windows 上自动找已安装阅读器；macOS 上首次选择即可。
- 在非 Windows 上生成 Windows 礼品时，PE 文件图标不会改（运行后的窗口图标仍然会用封面）；建议 Windows 礼品在 Windows 上生成。macOS 礼品在 Windows 上也能完整改图标、改名字和签名。

## 功能和边界

**Scrapbook（阅读器）**

- 首页：整屏照片开屏，按设置的间隔**顺序轮播 / 随机轮播**，切换是淡入淡出（时长可设，默认 1.2 秒）
- 相册墙：固定 3 列、封面按原图比例显示不同高度，瀑布流卡片、分页、键盘 ← → 翻页
- 相册页：居中阅读栏，文字与照片组交替；`#` 标题、`:::collage`、`!!折叠!!`、`==彩虹==`、`::quote`
- 灯箱：缩放、拖拽、左右键、循环、计数
- 最近打开、拖拽数据库、`.scrapbook` 双击关联（安装版）
- 只有亮色一套

**Scrapbook Studio（编辑器）**

- 相册列表、搜索、新建 / 删除
- 相册编辑：标题、日期、描述、封面、草稿、置顶
- 正文 Markdown 编辑器 + 工具栏 + 右侧实时预览
- 照片库：添加照片 / 视频 / 音频、设为封面、删除、勾选后插入单张 / 2·3·4 列照片组；可选「保留原文件」
- 首页照片：添加、删除、排序
- 站点设置：身份、开屏、相册墙、相册页、灯箱、观感
- 导出数据库（`VACUUM INTO` 生成干净的单文件副本；可选压缩版 / 包含原文件）
- 导入 JPG / PNG / WebP / HEIC / AVIF 图片，以及 MP4 / MOV / WebM / MKV、MP3 / M4A / WAV / FLAC 等音视频；默认压缩，可选保留原文件
- **礼品模式**：把阅读器、当前数据库和图标打包成 Windows exe 或 macOS zip；对方直接打开，不需要再装阅读器

**ffmpeg**

- **Windows Studio 安装包已内置 ffmpeg**（约 98 MB，位于安装目录的 `resources/ffmpeg.exe`）。
- **macOS Studio 也已经内置**：CI 下载 arm64 的 ffmpeg-static，放进 `resources/ffmpeg`。Apple Silicon 不需要另装。
- 源码构建：`pnpm app:build:studio` 会先运行 `pnpm ffmpeg:prepare`；Windows 优先复制 PATH 里的 `ffmpeg.exe`，macOS 下载 arm64 二进制。二进制不进 git。
- macOS 上如果内置 ffmpeg 不带 HEIC 解码，会自动退回系统 `sips` 解 HEIC/AVIF。
- 随包附带的 `ffmpeg-LICENSE.txt`（Windows 还包括 `ffmpeg-README.txt`）在 `resources/` 里。

**暂时没做的**

- 全文搜索、归档页、目录、友链
- 暗色模式
- 在非 Windows 主机上给 Windows 礼品改 PE 文件图标（窗口/任务栏图标仍然会改）

## 数据格式

`.scrapbook` 是普通 SQLite 数据库（`application_id = SCRA`，`user_version = 2`）：

| 表 | 内容 |
| --- | --- |
| `meta` | schema 版本、创建/更新时间 |
| `settings` | 这个相册的站点设置（JSON） |
| `albums` | slug、标题、日期、描述、正文、草稿、置顶、封面、Momo `slugId`、未知 frontmatter |
| `blobs` | 按 SHA-256 去重的媒体：kind / MIME、full / thumb / preview、宽高、主色、可选原文件、时长 |
| `photos` | 相册里的照片/视频/音频（文件名、blob、顺序），包括正文没引用的媒体 |
| `home_photos` | 首页照片池 |

图片存成 BLOB，所以一个文件就能分享；缩略图和 32px 占位图也存进去，翻相册不会卡。相同照片跨相册只存一份。

阅读器通过 Tauri 自定义协议从数据库里读图片（Windows 是 `http://sb.localhost/img/...`，macOS 是 `sb://localhost/img/...`），不落地、不启动本地服务器。

估算：608 张照片（母片长边 ≤ 2560 的 WebP）+ 缩略图 ≈ **274 MB**。

## 和 Momo 的兼容

开发期用 `scrapbook-cli import` 把 Momo 的 `src/content/blog` 一次性导入测试数据库：

- 目录：`<slug>/zh-cn.md` + 同目录照片
- frontmatter：`title / pubDate / description / image / draft / slugId / pinTop`，未知字段进 `extra_json`
- 正文：`#` 标题、段落、`![alt](./x.webp "图注")`、`:::collage{columns=N}`、`!!` / `==` / `++` / `::quote`
- 首页：`public/home` 的照片和 `preview/` 缩略图

导入报告会列出：草稿、缺图、正文没引用的照片、空目录。以正文为准，不擅自补图。

## 从源码开发

需要：**Node ≥ 22**、**pnpm 12**、**Rust stable**、Windows 上的 **WebView2**。

```bash
pnpm install
pnpm app:viewer     # 开发阅读器（Tauri 窗口）
pnpm app:studio     # 开发编辑器
pnpm dev:viewer     # 只起前端（浏览器里看布局）
pnpm dev:studio
```

打包 Windows 安装包：

```bash
pnpm app:build:viewer   # -> target/release/bundle/nsis/Scrapbook_*_setup.exe
pnpm app:build:studio   # -> target/release/bundle/nsis/Scrapbook Studio_*_setup.exe
```

只出可执行文件、不打安装包：

```bash
pnpm app:build:viewer:portable
pnpm app:build:studio:portable
```

macOS 包必须在 macOS 上构建，仓库自带的 GitHub Actions 会出 Apple Silicon（arm64）dmg。

### 导入 Momo 测试数据

```bash
cargo run --release -p scrapbook-cli -- import \
  --momo "D:\\path\\to\\Momo" \
  --out "dev-data\\momo.scrapbook" \
  --force
```

`dev-data/` 已在 `.gitignore` 里，不会进公开仓库。

### 生成示例数据库

```bash
cargo run -p scrapbook-cli -- demo fixtures/demo.scrapbook
```

示例数据库里的照片是脚本生成的渐变图，不含任何个人照片，可以安全地提交和分发。

### 目录

```
apps/
  viewer/         阅读器（Svelte + Tauri）
  studio/         编辑器（Svelte + Tauri）
packages/
  ui/             共享界面：相册墙、相册页、灯箱、正文渲染器、样式
  shared/         共享类型与格式化函数
crates/
  scrapbook-core/ SQLite schema、Momo 导入、图片管线、导出
  scrapbook-cli/  开发工具（import / inspect / export / demo）
fixtures/
  demo.scrapbook  占位图示例数据库（提交进仓库）
dev-data/         真实测试数据（忽略）
.github/workflows  Windows + macOS 构建
```

## 体积

- Viewer 安装包：约 **2.9 MB**
- Studio 安装包：约 **3.6 MB**
- 前端 JS：Viewer 约 78 KB gzip，Studio 约 85 KB gzip
- 字体：不打包，使用系统宋体 / 苹方，保持轻量（Windows 用 SimSun/微软雅黑，macOS 用 Songti SC/PingFang SC）
- 数据库：608 张照片约 **274 MB**
- 导入媒体默认压缩：图片 WebP（长边 ≤2560），视频 H.264 MP4（≤1920 宽），音频 AAC 128k
- 礼品包：Windows exe ≈ 阅读器 + 数据库；macOS zip ≈ `.app` + 数据库，压缩后略小

## 隐私

- 真实照片和测试数据库只在本地 `dev-data/`，**不会**提交进仓库。
- 仓库里的 `fixtures/demo.scrapbook` 是脚本生成的占位图。
- Viewer 不联网、不上传、不启动服务器。
- 数据库是普通 SQLite 文件；发给谁，谁就能看（也能用 Studio 改），这是分享的语义。

## License

代码以 MIT 发布；第三方组件见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。
