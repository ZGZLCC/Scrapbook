import type { FontFamily, FontSelection } from '@scrapbook/shared';
import { builtinFontFamilies } from '@scrapbook/ui/fonts';
import { api } from './tauri';

/**
 * 把 Studio 自带的默认字体写进当前数据库。
 *
 * 字体文件在 Studio 前端里只是构建资源；新建数据库或打开没有字体表的旧库时，
 * 才把它们读出来、编码后交给 Rust 存进 SQLite。阅读器完全不带这些文件。
 */

function toBase64(bytes: Uint8Array): string {
  let binary = '';
  const chunk = 0x4000;
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + chunk));
  }
  return btoa(binary);
}

export function missingBuiltinLabels(existing: FontFamily[]): string[] {
  const known = new Set(existing.map((family) => family.label));
  return builtinFontFamilies()
    .map((family) => family.label)
    .filter((label) => !known.has(label));
}

/** woff2 分片很多，按批送 IPC，避免单次消息过大。 */
const FACE_BATCH = 40;

export async function seedBuiltinFonts(
  existing: FontFamily[],
  onProgress?: (message: string) => void,
): Promise<FontSelection> {
  const families = builtinFontFamilies();
  const known = new Set(existing.map((family) => family.label));

  for (const family of families) {
    if (known.has(family.label)) continue;
    onProgress?.(`正在嵌入默认字体：${family.label}`);

    const fontId = await api.createFont(family.label, 'builtin');
    try {
      for (let start = 0; start < family.faces.length; start += FACE_BATCH) {
        const batch = family.faces.slice(start, start + FACE_BATCH);
        const faces = await Promise.all(
          batch.map(async (face) => {
            const response = await fetch(face.url);
            if (!response.ok) throw new Error(`读取内置字体失败：${family.label}`);
            const bytes = new Uint8Array(await response.arrayBuffer());
            return {
              weight: face.weight,
              style: face.style,
              unicodeRange: face.unicodeRange,
              format: face.format,
              data: toBase64(bytes),
            };
          }),
        );
        await api.addFontFaces(fontId, faces);
      }
    } catch (error) {
      await api.deleteFont(fontId).catch(() => {});
      throw error;
    }
  }

  const updated = await api.fonts();
  const byLabel = new Map(updated.map((family) => [family.label, family.id]));
  const selection: FontSelection = { serif: null, display: null, sans: null, mono: null };
  for (const family of families) {
    const id = byLabel.get(family.label);
    if (id != null) selection[family.role] = id;
  }
  return selection;
}
