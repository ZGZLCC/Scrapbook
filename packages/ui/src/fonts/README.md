# 内置字体

`fonts.css` 和 `manifest.json` 由 `script/fonts/build-ui-fonts.py` 生成。

- `fonts.css` 只给 **Studio 自己的界面**用（`apps/studio/src/main.ts` 引入）。
- `manifest.json` 是默认字体库清单：Studio 在新建 / 首次打开数据库时按它把字体写进 `.scrapbook`。
- **阅读器不引入这里的任何资源**；它只通过 `sb://localhost/font/<face_id>` 从数据库读字体。

| 目录 | family | 字重 | 范围 |
| --- | --- | --- | --- |
| `noto-serif-sc/` | Noto Serif SC | 400 / 700 | 全部 CJK 分片 |
| `eb-garamond/` | EB Garamond | 400 / 700 | latin + latin-ext |
| `lxgw-bright-medium/` | LXGW Bright Medium | 400（Medium） | 仅覆盖 GB2312 的分片 |
| `jetbrains-mono/` | JetBrains Mono Variable | 100–800 | latin |

## 以后加字体

1. 把 woff2 放进本目录新建的子目录，在 `fonts.css` 和 `manifest.json` 里补记录（带 `unicode-range` 更好）。
   或者把源包加进 `script/fonts/build-ui-fonts.py`，重新生成。
2. 默认字体库会按 `manifest.json` 里的 `role` 自动映射到正文 / 标题 / 界面 / 代码。
3. 字体许可证放进 `LICENSE.md`，并在 `THIRD_PARTY_NOTICES.md` 登记。

用户导入的字体不进入这个目录：Studio 通过文件选择器读取，Rust 直接存进数据库的 `font_faces` 表。

## 重新生成

```bash
python script/fonts/build-ui-fonts.py --momo "D:\\path\\to\\Momo"
```

需要 Momo 已经 `pnpm install`。生成结果直接提交，日常构建不需要 Python 或联网。
