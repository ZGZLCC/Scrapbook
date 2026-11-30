#!/usr/bin/env python3
"""把 Scrapbook 默认字体从 Momo 的 node_modules 里挑出来，整理成自托管资源。

用法（开发期一次性运行，产物提交进仓库）：

    python script/fonts/build-ui-fonts.py --momo "D:\\code\\Momo"

要求 Momo 已经 `pnpm install`。脚本只读取：

    node_modules/@fontsource/noto-serif-sc        正文字体（400 / 700，全部 CJK 切片）
    node_modules/@fontsource/eb-garamond         标题西文字体（400 / 700，latin + latin-ext）
    node_modules/@fontsource-variable/jetbrains-mono  等宽字体（latin，可变字重）
    node_modules/@chinese-fonts/lxgwwenkaibright 界面无衬线体（Medium，只保留 GB2312 覆盖的切片）

产物：
    fonts.css      Studio 自己界面用的 @font-face
    manifest.json  默认字体库清单；Studio 新建 / 打开旧库时按它把字体写进数据库
    */             woff2 分片

字体按 unicode-range 切成很多 woff2 分片，浏览器只加载页面实际用到的部分；
woff（旧格式）一律不要。
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "packages" / "ui" / "src" / "fonts"

FAMILIES = {
    "noto": ("noto-serif-sc", "Noto Serif SC", "serif"),
    "lxgw": ("lxgw-bright-medium", "LXGW Bright Medium", "sans"),
    "eb": ("eb-garamond", "EB Garamond", "display"),
    "mono": ("jetbrains-mono", "JetBrains Mono Variable", "mono"),
}

FAMILY_HEADERS = {
    "noto": "/* Noto Serif SC：正文（400 / 700）。按源码 unicode-range 分片，按需加载。 */",
    "lxgw": "/* LXGW Bright Medium：界面无衬线体。只保留覆盖 GB2312 的分片，约 2.3 MB。 */",
    "eb": "/* EB Garamond：标题、页脚等 display 字体，只带 latin / latin-ext。 */",
    "mono": "/* JetBrains Mono Variable：代码与数字。 */",
}


def gb2312_chars() -> set[int]:
    chars: set[int] = set()
    for hi in range(0xA1, 0xF8):
        for lo in range(0xA1, 0xFF):
            try:
                chars.add(ord(bytes([hi, lo]).decode("gb2312")))
            except UnicodeDecodeError:
                continue
    return chars


def parse_faces(css: str) -> list[dict[str, str]]:
    return [dict(re.findall(r"([-\w]+):\s*([^;]+);", body)) for body in re.findall(r"@font-face\s*\{([^}]*)\}", css)]


def range_hits(unicode_range: str, chars: set[int]) -> bool:
    for part in unicode_range.split(","):
        part = part.strip()
        if not part.upper().startswith("U+"):
            continue
        span = part[2:]
        if "-" in span:
            start, end = (int(value, 16) for value in span.split("-", 1))
            if any(start <= code <= end for code in chars):
                return True
        elif int(span, 16) in chars:
            return True
    return False


def woff2_url(face: dict[str, str]) -> str:
    src = face.get("src", "")
    match = re.search(r"url\((['\"]?)([^)'\"]+\.woff2)\1\)", src)
    if not match:
        raise SystemExit(f"找不到 woff2 源：{src[:80]}")
    return match.group(2)


def copy_slice(source_dir: Path, dest_dir: Path, filename: str, new_name: str | None = None) -> str:
    dest_dir.mkdir(parents=True, exist_ok=True)
    target = dest_dir / (new_name or Path(filename).name)
    shutil.copyfile(source_dir / filename, target)
    return target.name


def face_css(face: dict[str, str], url: str) -> str:
    family = face["font-family"]
    style = face.get("font-style", "normal")
    weight = face.get("font-weight", "400")
    lines = [
        "@font-face {",
        f"  font-family: {family};",
        f"  font-style: {style};",
        "  font-display: swap;",
        f"  font-weight: {weight};",
        f"  src: url(./{url}) format('woff2');",
    ]
    if "unicode-range" in face:
        lines.append(f"  unicode-range: {face['unicode-range']};")
    lines.append("}")
    return "\n".join(lines)


def manifest_face(folder: str, name: str, face: dict[str, str]) -> dict[str, str]:
    return {
        "file": f"{folder}/{name}",
        "weight": face.get("font-weight", "400"),
        "style": face.get("font-style", "normal"),
        "unicodeRange": face.get("unicode-range", ""),
        "format": "woff2",
    }


def build_noto(momo: Path) -> tuple[list[str], list[dict[str, str]]]:
    src = momo / "node_modules" / "@fontsource" / "noto-serif-sc"
    dest = OUT / "noto-serif-sc"
    blocks: list[str] = []
    faces: list[dict[str, str]] = []
    for weight in ("400", "700"):
        css = (src / f"{weight}.css").read_text(encoding="utf-8")
        for face in parse_faces(css):
            name = copy_slice(src, dest, woff2_url(face))
            blocks.append(face_css(face, f"noto-serif-sc/{name}"))
            faces.append(manifest_face("noto-serif-sc", name, face))
    return blocks, faces


def build_lxgw(momo: Path) -> tuple[list[str], list[dict[str, str]]]:
    src = momo / "node_modules" / "@chinese-fonts" / "lxgwwenkaibright" / "dist" / "LXGWBright-Medium"
    dest = OUT / "lxgw-bright-medium"
    chars = gb2312_chars()
    blocks: list[str] = []
    faces: list[dict[str, str]] = []
    index = 0
    for face in parse_faces((src / "result.css").read_text(encoding="utf-8")):
        if not range_hits(face["unicode-range"], chars):
            continue
        index += 1
        name = copy_slice(src, dest, woff2_url(face), f"lxgw-bright-medium-{index:03d}.woff2")
        blocks.append(face_css(face, f"lxgw-bright-medium/{name}"))
        faces.append(manifest_face("lxgw-bright-medium", name, face))
    return blocks, faces


def build_eb(momo: Path) -> tuple[list[str], list[dict[str, str]]]:
    src = momo / "node_modules" / "@fontsource" / "eb-garamond"
    dest = OUT / "eb-garamond"
    blocks: list[str] = []
    faces: list[dict[str, str]] = []
    for weight in ("400", "700"):
        for subset in ("latin", "latin-ext"):
            css = (src / f"{subset}-{weight}.css").read_text(encoding="utf-8")
            for face in parse_faces(css):
                name = copy_slice(src, dest, woff2_url(face))
                blocks.append(face_css(face, f"eb-garamond/{name}"))
                faces.append(manifest_face("eb-garamond", name, face))
    return blocks, faces


def build_mono(momo: Path) -> tuple[list[str], list[dict[str, str]]]:
    src = momo / "node_modules" / "@fontsource-variable" / "jetbrains-mono"
    dest = OUT / "jetbrains-mono"
    css = (src / "index.css").read_text(encoding="utf-8")
    blocks: list[str] = []
    faces: list[dict[str, str]] = []
    for face in parse_faces(css):
        if not face.get("unicode-range", "").startswith("U+0000-00FF"):
            continue
        if face.get("font-style") != "normal":
            continue
        name = copy_slice(src, dest, woff2_url(face))
        blocks.append(face_css(face, f"jetbrains-mono/{name}"))
        faces.append(manifest_face("jetbrains-mono", name, face))
    return blocks, faces


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--momo", required=True, type=Path, help="Momo 仓库根目录（需要已经 pnpm install）")
    args = parser.parse_args()
    momo = args.momo.resolve()

    for key, (folder, _, _) in FAMILIES.items():
        shutil.rmtree(OUT / folder, ignore_errors=True)

    parts: list[str] = []
    manifest_families: list[dict[str, object]] = []
    for key, builder in (
        ("noto", build_noto),
        ("lxgw", build_lxgw),
        ("eb", build_eb),
        ("mono", build_mono),
    ):
        blocks, faces = builder(momo)
        if not blocks:
            raise SystemExit(f"{key} 没有任何字体分片，检查 Momo node_modules")
        folder, label, role = FAMILIES[key]
        parts.append(FAMILY_HEADERS[key] + "\n" + "\n\n".join(blocks))
        manifest_families.append(
            {"key": folder, "label": label, "role": role, "faces": faces}
        )
        print(f"{key}: {len(blocks)} 个分片")

    (OUT / "fonts.css").write_text(
        "/* 由 script/fonts/build-ui-fonts.py 生成，不要手改。 */\n\n" + "\n\n".join(parts) + "\n",
        encoding="utf-8",
    )
    (OUT / "manifest.json").write_text(
        json.dumps({"families": manifest_families}, ensure_ascii=False, indent=0) + "\n",
        encoding="utf-8",
    )
    total = sum(path.stat().st_size for path in OUT.rglob("*.woff2"))
    print(f"完成：{total / 1048576:.2f} MB，CSS {((OUT / 'fonts.css').stat().st_size / 1024):.1f} KB")


if __name__ == "__main__":
    main()
