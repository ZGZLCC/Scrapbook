<script lang="ts">
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import type { HomePhoto, ImageSize } from '@scrapbook/shared';
  import { api } from '../lib/tauri';

  let {
    homePhotos,
    imageUrl,
    onRefresh,
    onError,
    onToast,
  }: {
    homePhotos: HomePhoto[];
    imageUrl: (hash: string, size: ImageSize) => string;
    onRefresh: () => Promise<void>;
    onError: (cause: unknown) => void;
    onToast: (message: string) => void;
  } = $props();

  let uploading = $state(false);
  let uploadLabel = $state('');
  let keepOriginal = $state(localStorage.getItem('scrapbook:keep-original') === '1');

  async function addPhotos() {
    const picked = await openDialog({
      multiple: true,
      directory: false,
      filters: [
        {
          name: '照片',
          extensions: ['jpg', 'jpeg', 'png', 'webp', 'heic', 'heif', 'avif'],
        },
      ],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;
    uploading = true;
    uploadLabel = '准备中…';
    try {
      let added = 0;
      const errors: string[] = [];
      for (let index = 0; index < paths.length; index++) {
        uploadLabel = `处理中 ${index + 1}/${paths.length}`;
        const result = await api.addHomePhotos([paths[index]], keepOriginal);
        added += result.added.length;
        errors.push(...result.errors);
      }
      if (errors.length) onError(errors.join('\n'));
      await onRefresh();
      if (added) onToast(`已添加 ${added} 张首页照片`);
    } catch (cause) {
      onError(cause);
    } finally {
      uploading = false;
      uploadLabel = '';
    }
  }

  async function remove(photo: HomePhoto) {
    if (!window.confirm(`从首页移除「${photo.filename}」？`)) return;
    try {
      await api.deleteHomePhoto(photo.id);
      await onRefresh();
    } catch (cause) {
      onError(cause);
    }
  }

  async function move(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= homePhotos.length) return;
    const ids = homePhotos.map((photo) => photo.id);
    const [item] = ids.splice(index, 1);
    ids.splice(target, 0, item);
    try {
      await api.reorderHomePhotos(ids);
      await onRefresh();
    } catch (cause) {
      onError(cause);
    }
  }
</script>

<div class="home-page">
  <header class="section-head">
    <div>
      <h2>首页照片</h2>
      <p>开屏会按这里的顺序定时轮播；设置为「固定一张」时用第一张或指定那张。</p>
    </div>
    <div class="home-actions">
      <label class="import-keep" title="把导入的原始文件也存进数据库，导出时可选择是否带上">
        <input
          type="checkbox"
          bind:checked={keepOriginal}
          onchange={() => localStorage.setItem('scrapbook:keep-original', keepOriginal ? '1' : '0')}
        />
        保留原文件
      </label>
      <button class="momo-btn momo-btn--primary" type="button" onclick={addPhotos} disabled={uploading}>
        {uploading ? uploadLabel : '添加照片'}
      </button>
    </div>
  </header>

  {#if homePhotos.length === 0}
    <div class="empty-state">
      <p>还没有首页照片。</p>
      <p>加几张横图，打开 Viewer 时第一屏会好看很多。</p>
    </div>
  {:else}
    <div class="home-grid">
      {#each homePhotos as photo, index (photo.id)}
        <div class="home-tile">
          <img src={imageUrl(photo.blobHash, 'thumb')} alt={photo.filename} loading="lazy" decoding="async" />
          <div class="home-tile-bar">
            <span class="home-index">{index + 1}</span>
            <span class="home-name" title={photo.filename}>{photo.filename}</span>
            <div class="home-actions">
              <button type="button" title="前移" disabled={index === 0} onclick={() => move(index, -1)}>←</button>
              <button type="button" title="后移" disabled={index === homePhotos.length - 1} onclick={() => move(index, 1)}>→</button>
              <button type="button" class="home-remove" title="移除" onclick={() => remove(photo)}>×</button>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
