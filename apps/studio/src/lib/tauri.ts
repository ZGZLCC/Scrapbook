import { invoke } from '@tauri-apps/api/core';
import type {
  AlbumDetail,
  AlbumDraft,
  AlbumSummary,
  HomePhoto,
  ImageSize,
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

export interface GiftResult {
  path: string;
  size: number;
  viewer: string;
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
  createAlbum: (draft: AlbumDraft) => invoke<void>('create_album', { draft }),
  updateAlbum: (draft: AlbumDraft) => invoke<void>('update_album', { draft }),
  deleteAlbum: (slug: string) => invoke<void>('delete_album', { slug }),
  addPhotos: (albumSlug: string, paths: string[]) =>
    invoke<AddPhotosResult>('add_photos', { albumSlug, paths }),
  addHomePhotos: (paths: string[]) =>
    invoke<AddHomePhotosResult>('add_home_photos', { paths }),
  setCover: (albumSlug: string, filename: string) =>
    invoke<void>('set_cover', { albumSlug, filename }),
  deletePhoto: (albumSlug: string, filename: string) =>
    invoke<void>('delete_photo', { albumSlug, filename }),
  deleteHomePhoto: (id: number) => invoke<void>('delete_home_photo', { id }),
  reorderHomePhotos: (ids: number[]) =>
    invoke<void>('reorder_home_photos', { ids }),
  exportDatabase: (destination: string) =>
    invoke<void>('export_database', { destination }),
  createGift: (destination: string, viewerPath?: string) =>
    invoke<GiftResult>('create_gift', { destination, viewerPath }),
  reveal: () => invoke<void>('reveal_database'),
};
