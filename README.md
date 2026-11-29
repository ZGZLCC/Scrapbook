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

- 创作：装 Studio（带实时预览），新建数据库、放照片、写正文，导出 `.scrapbook`。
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
4. 点「导出数据库」，得到一份干净的 `.scrapbook`；
5. 双击它，或用 **Scrapbook** 打开。
6. 想送一整本相册：Studio 侧栏点「制作礼品 exe」，得到一个 `<名字>.exe`，发这一个文件就够了。

Windows 需要 WebView2。Windows 10/11 一般已自带；如果启动报缺少 WebView2，安装微软的 Evergreen Runtime 即可。

### macOS

macOS 包在 GitHub Actions 里构建，产物是 `.dmg`：

1. 仓库 Actions → **Build Scrapbook** → Run workflow；
2. 下载 `scrapbook-macos` artifact，解压得到两个 dmg；
3. 打开 dmg，把 App 拖进「应用程序」。

项目默认 ad-hoc 签名，没有 Apple 开发者账号。首次打开如果被 Gatekeeper 拦住：右键 App →「打开」→ 再确认一次。

## 礼品模式

Studio 侧栏「制作礼品 exe」会把当前数据库、阅读器和一张封面图标合成一个 `<名字>.exe`：

- 对方双击就打开整本相册，不需要装阅读器，也不会看到数据库切换菜单。
- 第一次打开会把数据库解到本机缓存（大小约等于数据库），之后直接复用；删掉缓存或换电脑会重新解一次。
- 文件是普通 Windows exe；名字在保存时改，运行后的窗口/任务栏图标用相册封面。
- 目前只支持 Windows 单文件；macOS 的 `.app` 礼品包还没做，文件图标也仍是 Scrapbook 阅读器的图标（PE 资源后续再做）。

## 功能和边界

**Scrapbook（阅读器）**

- 首页：整屏照片开屏，按设置的间隔定时轮播（默认 8 秒）
- 相册墙：瀑布流卡片、分页、键盘 ← → 翻页
- 相册页：居中阅读栏，文字与照片组交替；`#` 标题、`:::collage`、`!!折叠!!`、`==彩虹==`、`::quote`
- 灯箱：缩放、拖拽、左右键、循环、计数
- 最近打开、拖拽数据库、`.scrapbook` 双击关联（安装版）
- 只有亮色一套

**Scrapbook Studio（编辑器）**

- 相册列表、搜索、新建 / 删除
- 相册编辑：标题、日期、描述、封面、草稿、置顶
- 正文 Markdown 编辑器 + 工具栏 + 右侧实时预览
- 照片库：添加、设为封面、删除、勾选后插入单张 / 2·3·4 列照片组
- 首页照片：添加、删除、排序
- 站点设置：身份、开屏、相册墙、相册页、灯箱、观感
- 导出数据库（`VACUUM INTO` 生成干净的单文件副本）
- **礼品模式**：把阅读器、当前数据库和封面图标合成一个 `<名字>.exe`；对方双击直接打开，不需要再装阅读器，也不会出现数据库菜单

**暂时没做的**

- HEIC / AVIF 导入（第一版支持 JPG / PNG / WebP；第二版接 Windows WIC 和 macOS `sips`）
- 全文搜索、归档页、目录、友链
- 暗色模式
- 礼品模式的 macOS `.app` 包（目前只做 Windows 单文件 exe）
- 礼品 exe 的文件图标仍是 Scrapbook 阅读器；运行后的窗口/任务栏图标会用相册封面。要改文件图标需要写 PE 资源，后续再加。

## 数据格式

`.scrapbook` 是普通 SQLite 数据库（`application_id = SCRA`，`user_version = 1`）：

| 表 | 内容 |
| --- | --- |
| `meta` | schema 版本、创建/更新时间 |
| `settings` | 这个相册的站点设置（JSON） |
| `albums` | slug、标题、日期、描述、正文、草稿、置顶、封面、Momo `slugId`、未知 frontmatter |
| `blobs` | 按 SHA-256 去重的图片：full / thumb / preview、宽高、主色 |
| `photos` | 相册里的照片（文件名、blob、顺序），包括正文没引用的照片 |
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

macOS 包必须在 macOS 上构建，仓库自带的 GitHub Actions 会出 universal dmg。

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
- 礼品 exe：阅读器 + 数据库 + 封面图标，测试库约 **300 MB**

## 隐私

- 真实照片和测试数据库只在本地 `dev-data/`，**不会**提交进仓库。
- 仓库里的 `fixtures/demo.scrapbook` 是脚本生成的占位图。
- Viewer 不联网、不上传、不启动服务器。
- 数据库是普通 SQLite 文件；发给谁，谁就能看（也能用 Studio 改），这是分享的语义。

## License

代码以 MIT 发布；第三方组件见 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)。
