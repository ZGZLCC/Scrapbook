<script lang="ts">
  import { save as saveDialog } from '@tauri-apps/plugin-dialog';
  import type { ScrapbookInfo } from '@scrapbook/shared';
  import { formatBytes } from '@scrapbook/shared';
  import { api } from '../lib/tauri';

  let {
    info,
    onClose,
    onExported,
  }: {
    info: ScrapbookInfo;
    onClose: () => void;
    onExported: (path: string) => void;
  } = $props();

  let includeOriginals = $state(false);
  let busy = $state(false);
  let error = $state('');

  async function save() {
    if (busy) return;
    const destination = await saveDialog({
      defaultPath: `${(info.title || 'Scrapbook').replace(/[\\/:*?"<>|]/g, '-')}.scrapbook`,
      filters: [{ name: 'Scrapbook 数据库', extensions: ['scrapbook'] }],
    });
    if (!destination) return;
    if (destination.toLowerCase() === info.path.toLowerCase()) {
      error = '不能覆盖正在编辑的数据库，请换一个文件名';
      return;
    }
    busy = true;
    error = '';
    try {
      await api.exportDatabase(destination, includeOriginals);
      onExported(destination);
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }
</script>

<div class="export-overlay" role="presentation">
  <button class="gift-scrim" type="button" aria-label="关闭" onclick={onClose}></button>
  <div class="export-dialog" role="dialog" aria-modal="true" aria-label="导出数据库">
    <header class="gift-head">
      <div>
        <h2>导出数据库</h2>
        <p>当前数据库 {formatBytes(info.sizeBytes)}</p>
      </div>
      <button class="gift-close" type="button" aria-label="关闭" onclick={onClose}>×</button>
    </header>

    <div class="export-options">
      <button
        class="export-option"
        class:is-active={!includeOriginals}
        type="button"
        onclick={() => (includeOriginals = false)}
      >
        <strong>压缩版</strong>
        <span>只带 WebP / MP4 / M4A 压缩文件，体积小，适合直接分享。</span>
      </button>
      <button
        class="export-option"
        class:is-active={includeOriginals}
        type="button"
        onclick={() => (includeOriginals = true)}
      >
        <strong>包含原文件</strong>
        <span>把导入时保留的 JPG / HEIC / 视频 / 音频原文件一起带上，体积更大。</span>
      </button>
    </div>

    {#if error}<p class="gift-error">{error}</p>{/if}

    <footer class="gift-foot">
      <div class="gift-size-hint">原文件只在导入时勾选「保留原文件」才会存在</div>
      <div class="gift-inline">
        <button class="momo-btn" type="button" onclick={onClose} disabled={busy}>取消</button>
        <button class="momo-btn momo-btn--primary" type="button" onclick={save} disabled={busy}>
          {busy ? '正在导出…' : '选择位置并导出'}
        </button>
      </div>
    </footer>
  </div>
</div>
