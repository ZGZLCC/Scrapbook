import type { FontRole } from '@scrapbook/shared';
import manifest from './manifest.json';

/**
 * Studio 自带的默认字体库。
 *
 * manifest.json 由 script/fonts/build-ui-fonts.py 生成，记录每个分片的字重、
 * unicode-range 和格式；真正的 woff2 文件由 Vite 以 URL 形式提供。
 * 只有 Studio 会引用这个模块，所以阅读器的安装包里不会出现字体文件。
 */

export interface BuiltinFontFace {
  file: string;
  weight: string;
  style: string;
  unicodeRange: string;
  format: string;
  url: string;
}

export interface BuiltinFontFamily {
  key: string;
  label: string;
  role: FontRole;
  faces: BuiltinFontFace[];
}

const assetUrls = import.meta.glob('./**/*.woff2', {
  eager: true,
  query: '?url',
  import: 'default',
}) as Record<string, string>;

export function builtinFontFamilies(): BuiltinFontFamily[] {
  return manifest.families.map((family) => ({
    key: family.key,
    label: family.label,
    role: family.role as FontRole,
    faces: family.faces.map((face) => ({
      ...face,
      url: assetUrls[`./${face.file}`] || '',
    })),
  }));
}
