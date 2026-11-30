import { invoke } from '@tauri-apps/api/core';
import type {
  AlbumDetail,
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
  gift: boolean;
}

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/**
 * 图片走 Tauri 自定义协议，直接从数据库 BLOB 读，不落地、不启服务器。
 * Windows/Android 的自定义协议是 http://<scheme>.localhost；macOS/Linux 是 scheme://localhost。
 */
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

export const api = {
  startup: () => invoke<StartupInfo>('startup_info'),
  openDatabase: (path: string, gift = false) =>
    invoke<ScrapbookInfo>('open_database', { path, gift }),
  closeDatabase: () => invoke<void>('close_database'),
  currentDatabase: () => invoke<ScrapbookInfo | null>('current_database'),
  settings: () => invoke<Settings>('settings'),
  albums: () => invoke<AlbumSummary[]>('albums', { includeDrafts: false }),
  album: (slug: string) => invoke<AlbumDetail>('album', { slug, includeDrafts: false }),
  homePhotos: () => invoke<HomePhoto[]>('home_photos'),
  fonts: () => invoke<FontFamily[]>('fonts'),
  music: () => invoke<MusicTrack[]>('music'),
  reveal: () => invoke<void>('reveal_database'),
};
