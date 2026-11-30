import { invoke } from '@tauri-apps/api/core';
import type {
  AlbumDetail,
  AlbumDraft,
  AlbumSummary,
  FontFamily,
  HomePhoto,
  ImageSize,
  MusicTrack,
  RecentDatabase,
  ScrapbookInfo,
  Settings,
} from '@scrapbook/shared';

export interface StartupInfo {
  path: string | null;
  recent: RecentDatabase[];
}

export interface AddPhotosResult {
  added: Array<{
    id: number;
    filename: string;
    blobHash: string;
    width: number;
    height: number;
    color: string;
    used: boolean;
  }>;
  errors: string[];
}

export interface AddHomePhotosResult {
  added: HomePhoto[];
  errors: string[];
}

export interface AddMusicResult {
  added: MusicTrack[];
  errors: string[];
}

export interface GiftOptions {
  format: 'windows' | 'macos' | string;
  destination: string;
  name: string;
  iconPath?: string | null;
  template?: string | null;
}

export interface GiftResult {
  path: string;
  size: number;
  format: string;
  iconApplied: boolean;
  template: string;
  warning?: string | null;
}

export interface GiftTemplates {
  platform: string;
  windows: string | null;
  macos: string | null;
}

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function imageUrl(hash: string, size: ImageSize): string {
  if (!hash) return '';
  const base = /Windows/i.test(navigator.userAgent)
    ? 'http://sb.localhost'
    : 'sb://localhost';
  return `${base}/img/${encodeURIComponent(hash)}/${size}`;
}

export function fontUrl(faceId: number): string {
  const base = /Windows/i.test(navigator.userAgent)
    ? 'http://sb.localhost'
    : 'sb://localhost';
  return `${base}/font/${faceId}`;
}

export interface FontFaceInput {
  weight?: string;
  style?: string;
  unicodeRange?: string;
  format: string;
  data: string;
}

export const api = {
  startup: () => invoke<StartupInfo>('startup_info'),
  createDatabase: (path: string, overwrite = true) =>
    invoke<ScrapbookInfo>('create_database', { path, overwrite }),
  openDatabase: (path: string) => invoke<ScrapbookInfo>('open_database', { path }),
  currentDatabase: () => invoke<ScrapbookInfo | null>('current_database'),
  settings: () => invoke<Settings>('settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  albums: () => invoke<AlbumSummary[]>('albums'),
  album: (slug: string) => invoke<AlbumDetail>('album', { slug }),
  homePhotos: () => invoke<HomePhoto[]>('home_photos'),
  music: () => invoke<MusicTrack[]>('music'),
  addMusic: (paths: string[]) => invoke<AddMusicResult>('add_music', { paths }),
  deleteMusic: (id: number) => invoke<void>('delete_music', { id }),
  fonts: () => invoke<FontFamily[]>('fonts'),
  fontsSeeded: () => invoke<boolean>('fonts_seeded'),
  markFontsSeeded: () => invoke<void>('mark_fonts_seeded'),
  importFont: (path: string) => invoke<void>('import_font', { path }),
  createFont: (label: string, source: string) =>
    invoke<number>('create_font', { label, source }),
  addFontFaces: (fontId: number, faces: FontFaceInput[]) =>
    invoke<void>('add_font_faces', { fontId, faces }),
  deleteFont: (fontId: number) => invoke<void>('delete_font', { fontId }),
  createAlbum: (draft: AlbumDraft) => invoke<void>('create_album', { draft }),
  updateAlbum: (draft: AlbumDraft) => invoke<void>('update_album', { draft }),
  deleteAlbum: (slug: string) => invoke<void>('delete_album', { slug }),
  addPhotos: (albumSlug: string, paths: string[], keepOriginal = false) =>
    invoke<AddPhotosResult>('add_photos', { albumSlug, paths, keepOriginal }),
  addHomePhotos: (paths: string[], keepOriginal = false) =>
    invoke<AddHomePhotosResult>('add_home_photos', { paths, keepOriginal }),
  setCover: (albumSlug: string, filename: string) =>
    invoke<void>('set_cover', { albumSlug, filename }),
  deletePhoto: (albumSlug: string, filename: string) =>
    invoke<void>('delete_photo', { albumSlug, filename }),
  deleteHomePhoto: (id: number) => invoke<void>('delete_home_photo', { id }),
  reorderHomePhotos: (ids: number[]) =>
    invoke<void>('reorder_home_photos', { ids }),
  exportDatabase: (destination: string, includeOriginals = false) =>
    invoke<void>('export_database', { destination, includeOriginals }),
  createGift: (options: GiftOptions) => invoke<GiftResult>('create_gift', { options }),
  giftTemplates: () => invoke<GiftTemplates>('gift_templates'),
  giftIconPreview: (iconPath?: string | null) =>
    invoke<number[]>('gift_icon_preview', { iconPath }),
  reveal: () => invoke<void>('reveal_database'),
};
