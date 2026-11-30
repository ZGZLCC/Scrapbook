/** Studio 与 Viewer 共用的数据类型与格式化函数。字段名与 Rust serde camelCase 对齐。 */

export type ImageSize = 'full' | 'thumb' | 'preview';

export interface HeroSettings {
  enable: boolean;
  title: string;
  subtitle: string;
  mask: number;
  /** carousel = 顺序轮播；random = 随机轮播；fixed = 固定一张 */
  mode: 'carousel' | 'random' | 'fixed' | string;
  intervalSecs: number;
  /** fade = 淡入淡出；none = 直接切换 */
  transition: 'fade' | 'none' | string;
  fadeSecs: number;
  fixedHash: string | null;
}

export interface WallSettings {
  columns: number;
  gap: number;
  radius: number;
  perPage: number;
  /** natural = 封面按原图比例完整显示；crop = 统一比例自动裁剪 */
  coverFit: 'natural' | 'crop' | string;
  showDate: boolean;
  showCount: boolean;
  showDescription: boolean;
  pager: 'numbers' | 'prevnext' | string;
  sort: 'newest' | 'oldest' | string;
  keyboardPaging: boolean;
}

export interface AlbumSettings {
  gap: number;
  radius: number;
  hover: 'zoom' | 'index' | 'none' | string;
  showCount: boolean;
}

export interface ViewerSettings {
  counter: boolean;
  loop: boolean;
  animation: 'fly' | 'fade' | 'none' | string;
  backdrop: number;
  caption: boolean;
  doubleTapZoom: boolean;
}

export interface ThemeSettings {
  /** system = 跟随系统；light / dark = 强制亮色 / 暗色 */
  mode: 'system' | 'light' | 'dark' | string;
  lqip: boolean;
  aos: boolean;
}

export interface MusicSettings {
  /** sequential = 顺序循环；random = 随机；fixed = 固定一首 */
  mode: 'sequential' | 'random' | 'fixed' | string;
  /** fixed 模式固定播放的曲目 id */
  fixedId: number | null;
}

/** 字体在版式里的四种用途，分别对应一个 CSS 变量。 */
export type FontRole = 'serif' | 'display' | 'sans' | 'mono';

/** 每类用途选一个字体；null = 用系统默认字体。 */
export interface FontSelection {
  serif: number | null;
  display: number | null;
  sans: number | null;
  mono: number | null;
}

export interface FontFaceInfo {
  id: number;
  weight: string;
  style: string;
  /** 空字符串表示这个字体文件覆盖全部字符 */
  unicodeRange: string;
  format: string;
  size: number;
}

export interface FontFamily {
  id: number;
  label: string;
  /** builtin = Studio 自带；imported = 用户导入 */
  source: string;
  faces: FontFaceInfo[];
}

export interface Settings {
  title: string;
  subtitle: string;
  description: string;
  hero: HeroSettings;
  wall: WallSettings;
  album: AlbumSettings;
  viewer: ViewerSettings;
  theme: ThemeSettings;
  fonts: FontSelection;
  music: MusicSettings;
}

export interface AlbumSummary {
  id: number;
  slug: string;
  title: string;
  publishedAt: string;
  description: string;
  draft: boolean;
  pinTop: number;
  coverHash: string | null;
  coverName: string;
  coverWidth: number | null;
  coverHeight: number | null;
  /** 文件夹里实际存着的照片 */
  photoCount: number;
  /** 正文引用到的照片，卡片上显示的张数 */
  refCount: number;
  /** 卡片上的一句话摘要 */
  excerpt: string;
  /** Momo 的 slugId；保存时原样带回 */
  legacySlug: string;
  /** 未知 frontmatter，保存时原样带回 */
  extraJson: string;
  updatedAt: string;
}

export interface AlbumLink {
  slug: string;
  title: string;
}

export interface Photo {
  id: number;
  filename: string;
  blobHash: string;
  width: number;
  height: number;
  color: string;
  /** image | video | audio */
  kind: string;
  mime: string;
  hasOriginal: boolean;
  duration: number | null;
  used: boolean;
}

export interface AlbumDetail {
  album: AlbumSummary;
  body: string;
  photos: Photo[];
  older: AlbumLink | null;
  newer: AlbumLink | null;
}

export interface HomePhoto {
  id: number;
  filename: string;
  blobHash: string;
  width: number;
  height: number;
  color: string;
}

export interface MusicTrack {
  id: number;
  filename: string;
  blobHash: string;
  mime: string;
  duration: number | null;
  /** 数据库里压缩后音频的字节数 */
  size: number;
}

export interface ScrapbookInfo {
  path: string;
  title: string;
  subtitle: string;
  albumCount: number;
  photoCount: number;
  draftCount: number;
  homePhotoCount: number;
  sizeBytes: number;
  createdAt: string;
  updatedAt: string;
}

export interface RecentDatabase {
  path: string;
  title: string;
  subtitle: string;
  openedAt: string;
}

export interface AlbumDraft {
  slug: string;
  title: string;
  publishedAt: string;
  description: string;
  body: string;
  draft: boolean;
  pinTop: number;
  coverName: string;
  legacySlug: string;
  extraJson: string;
}

/** 2025-05-04 → 2025年5月4日 */
export function formatDate(value: string): string {
  const match = /^(\d{4})-(\d{2})(?:-(\d{2}))?/.exec(value || '');
  if (!match) return value || '';
  const [, year, month, day] = match;
  return day ? `${year}年${Number(month)}月${Number(day)}日` : `${year}年${Number(month)}月`;
}

export function formatBytes(bytes: number): string {
  if (!bytes) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  const index = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  return `${(bytes / 1024 ** index).toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

/** 自然排序：001 < 002 < 010，给照片文件名用 */
export function naturalCompare(a: string, b: string): number {
  return a.localeCompare(b, 'zh-CN', { numeric: true, sensitivity: 'base' });
}

export function plainExcerpt(body: string, limit = 80): string {
  const text = body
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/:::[^\n]*/g, ' ')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, ' ')
    .replace(/[#>*_~`]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  return text.length > limit ? `${text.slice(0, limit)}…` : text;
}

/** 正文里的本地图片引用（去掉 ./），用来标记照片库的「已用」状态。 */
export function extractImageRefs(body: string): string[] {
  const refs: string[] = [];
  const pattern = /!\[[^\]]*\]\(\s*(<[^>]+>|[^)]+?)(?:\s+["'][^"']*["'])?\s*\)/g;
  for (const match of body.matchAll(pattern)) {
    let url = (match[1] || '').replace(/^<|>$/g, '').trim();
    if (!url || /^(https?:|data:|#)/i.test(url)) continue;
    while (url.startsWith('./')) url = url.slice(2);
    url = url.replace(/^\/+/, '');
    try {
      url = decodeURIComponent(url);
    } catch {
      // 保留原样
    }
    refs.push(url);
  }
  return refs;
}

