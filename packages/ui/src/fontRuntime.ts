import type { FontFamily, FontRole, FontSelection } from '@scrapbook/shared';

/** 字体在版式里的用途 → 设置页文案。 */
export const FONT_ROLE_LABELS: Record<FontRole, string> = {
  serif: '正文',
  display: '标题',
  sans: '界面小字',
  mono: '代码',
};

/** 没有选择字体时用的系统栈；阅读器安装包里不带任何字体，靠这些兜底。 */
const FALLBACKS: Record<FontRole, string> = {
  serif: '"Source Han Serif SC", "Songti SC", STSong, SimSun, "Times New Roman", serif',
  display: '"Songti SC", "Times New Roman", serif',
  sans: 'ui-sans-serif, system-ui, -apple-system, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif',
  mono: '"Fira Code", "Cascadia Code", Consolas, monospace',
};

const VARIABLES: Record<FontRole, string> = {
  serif: '--momo-font-serif',
  display: '--momo-font-display',
  sans: '--momo-font-sans',
  mono: '--momo-font-mono',
};

export const FONT_ROLES: FontRole[] = ['serif', 'display', 'sans', 'mono'];

const STYLE_ID = 'sb-font-faces';

function cssFormat(format: string): string {
  switch (format) {
    case 'woff2':
      return 'woff2';
    case 'woff':
      return 'woff';
    case 'ttf':
      return 'truetype';
    case 'otf':
      return 'opentype';
    default:
      return 'woff2';
  }
}

function cssFamily(id: number): string {
  return `"SB Font ${id}"`;
}

// 数据库可能来自别人，@font-face 的字段不能直接拼进 CSS。
function safeWeight(value: string): string {
  const weight = (value || '').trim();
  return /^\d{3}(?:\s+\d{3})?$/.test(weight) ? weight : '400';
}

function safeStyle(value: string): string {
  const style = (value || '').trim();
  return style === 'italic' || style === 'oblique' ? style : 'normal';
}

function safeUnicodeRange(value: string): string {
  const range = (value || '').trim();
  if (!range) return '';
  return /^[Uu+0-9A-Fa-f,\-?\s]+$/.test(range) ? range : '';
}

/** 只给传入的家族生成 @font-face；两个数据库共用一套样式时先清掉旧的。 */
export function fontFaceCss(
  families: FontFamily[],
  urlForFace: (faceId: number) => string,
): string {
  const seen = new Set<number>();
  const blocks: string[] = [];
  for (const family of families) {
    for (const face of family.faces) {
      if (seen.has(face.id)) continue;
      seen.add(face.id);
      const parts = [
        `font-family:${cssFamily(family.id)}`,
        `font-style:${safeStyle(face.style)}`,
        `font-weight:${safeWeight(face.weight)}`,
        'font-display:swap',
        `src:url("${urlForFace(face.id)}") format("${cssFormat(face.format)}")`,
      ];
      const range = safeUnicodeRange(face.unicodeRange);
      if (range) parts.push(`unicode-range:${range}`);
      blocks.push(`@font-face{${parts.join(';')}}`);
    }
  }
  return blocks.join('\n');
}

let styleEl: HTMLStyleElement | null = null;

export function installFontFaces(css: string) {
  if (!styleEl || !styleEl.isConnected) {
    styleEl = document.getElementById(STYLE_ID) as HTMLStyleElement | null;
    if (!styleEl) {
      styleEl = document.createElement('style');
      styleEl.id = STYLE_ID;
      document.head.appendChild(styleEl);
    }
  }
  styleEl.textContent = css;
}

export function fontStacks(
  selection: FontSelection | null | undefined,
  families: FontFamily[],
): Record<FontRole, string> {
  const byId = new Map(families.map((family) => [family.id, family]));
  const stacks = {} as Record<FontRole, string>;
  for (const role of FONT_ROLES) {
    const id = selection?.[role];
    const family = id == null ? undefined : byId.get(id);
    stacks[role] = family
      ? `${cssFamily(family.id)}, ${FALLBACKS[role]}`
      : FALLBACKS[role];
  }
  return stacks;
}

/** 生成可直接放进 style 属性的四个变量。 */
export function fontVars(
  selection: FontSelection | null | undefined,
  families: FontFamily[],
): string {
  const stacks = fontStacks(selection, families);
  return FONT_ROLES.map((role) => `${VARIABLES[role]}:${stacks[role]}`).join(';');
}

export function selectedFamilies(
  selection: FontSelection | null | undefined,
  families: FontFamily[],
): FontFamily[] {
  const byId = new Map(families.map((family) => [family.id, family]));
  const result: FontFamily[] = [];
  const seen = new Set<number>();
  for (const role of FONT_ROLES) {
    const id = selection?.[role];
    if (id == null || seen.has(id)) continue;
    const family = byId.get(id);
    if (family) {
      seen.add(id);
      result.push(family);
    }
  }
  return result;
}

export async function waitForFonts(timeout = 800): Promise<void> {
  if (!document.fonts) return;
  await Promise.race([
    document.fonts.ready,
    new Promise<void>((resolve) => window.setTimeout(resolve, timeout)),
  ]);
}

/** Viewer：按数据库里的选择设置根变量。 */
export async function applyRootFonts(
  selection: FontSelection | null | undefined,
  families: FontFamily[],
  urlForFace: (faceId: number) => string,
): Promise<void> {
  const chosen = selectedFamilies(selection, families);
  installFontFaces(fontFaceCss(chosen, urlForFace));
  const stacks = fontStacks(selection, families);
  for (const role of FONT_ROLES) {
    document.documentElement.style.setProperty(VARIABLES[role], stacks[role]);
  }
  await waitForFonts();
}

export function resetRootFonts() {
  for (const role of FONT_ROLES) {
    document.documentElement.style.removeProperty(VARIABLES[role]);
  }
  installFontFaces('');
}
