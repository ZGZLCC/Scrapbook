<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import type { ScrapbookInfo, Settings } from '@scrapbook/shared';
  import { api, type GiftResult, type GiftTemplates } from '../lib/tauri';

  let {
    info,
    settings,
    onClose,
    onCreated,
  }: {
    info: ScrapbookInfo;
    settings: Settings;
    onClose: () => void;
    onCreated: (result: GiftResult) => void;
  } = $props();

  type Format = 'windows' | 'macos';

  let format = $state<Format>('windows');
  let name = $state(settings.title || info.title || 'Scrapbook');
  let iconPath = $state<string | null>(null);
  let iconUrl = $state<string | null>(null);
  let loadingIcon = $state(false);
  let templates = $state<GiftTemplates | null>(null);
  let selectedTemplate = $state<Record<Format, string | null>>({ windows: null, macos: null });
  let busy = $state(false);
  let error = $state('');

  const isMacHost = /Macintosh|Mac OS/i.test(navigator.userAgent);

  function fileName(path: string | null | undefined): string {
    if (!path) return '';
    return path.split(/[\\/]/).pop() || path;
  }

  function templateFor(next: Format): string | null {
    return selectedTemplate[next] || templates?.[next] || null;
  }

  async function loadPreview(path: string | null) {
    loadingIcon = true;
    try {
      const bytes = await api.giftIconPreview(path);
      if (iconUrl) URL.revokeObjectURL(iconUrl);
      iconUrl = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: 'image/png' }));
    } catch (cause) {
      error = String(cause);
    } finally {
      loadingIcon = false;
    }
  }

  async function chooseIcon() {
    const selected = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: '图片', extensions: ['jpg', 'jpeg', 'png', 'webp'] }],
    });
    if (typeof selected !== 'string') return;
    iconPath = selected;
    await loadPreview(selected);
  }

  async function resetIcon() {
    iconPath = null;
    await loadPreview(null);
  }

  async function chooseTemplate() {
    if (format === 'windows') {
      const selected = await openDialog({
        multiple: false,
        directory: false,
        filters: [{ name: 'Windows 阅读器', extensions: ['exe'] }],
      });
      if (typeof selected === 'string') {
        selectedTemplate = { ...selectedTemplate, windows: selected };
        localStorage.setItem('scrapbook:gift-template:windows', selected);
      }
      return;
    }

    const selected = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: 'macOS App / 压缩包', extensions: ['app', 'zip'] }],
    });
    if (typeof selected === 'string') {
      selectedTemplate = { ...selectedTemplate, macos: selected };
      localStorage.setItem('scrapbook:gift-template:macos', selected);
    }
  }

  async function chooseMacFolder() {
    const selected = await openDialog({ multiple: false, directory: true });
    if (typeof selected !== 'string') return;
    selectedTemplate = { ...selectedTemplate, macos: selected };
    localStorage.setItem('scrapbook:gift-template:macos', selected);
  }

  async function generate() {
    if (busy) return;
    const cleanName = name.trim() || settings.title || 'Scrapbook';
    const ext = format === 'windows' ? 'exe' : 'zip';
    const destination = await saveDialog({
      defaultPath: `${cleanName.replace(/[\\/:*?"<>|]/g, '-')}.${ext}`,
      filters: [
        format === 'windows'
          ? { name: 'Windows 应用', extensions: ['exe'] }
          : { name: 'macOS 礼品包', extensions: ['zip'] },
      ],
    });
    if (!destination) return;
    busy = true;
    error = '';
    try {
      const result = await api.createGift({
        format,
        destination,
        name: cleanName,
        iconPath,
        template: templateFor(format),
      });
      onCreated(result);
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  onMount(async () => {
    try {
      templates = await api.giftTemplates();
      format = templates.platform === 'macos' ? 'macos' : 'windows';
      selectedTemplate = {
        windows: localStorage.getItem('scrapbook:gift-template:windows'),
        macos: localStorage.getItem('scrapbook:gift-template:macos'),
      };
    } catch (cause) {
      error = String(cause);
    }
    await loadPreview(null);
  });
</script>

<div class="gift-overlay" role="presentation">
  <button class="gift-scrim" type="button" aria-label="关闭" onclick={onClose}></button>
  <div class="gift-dialog" role="dialog" aria-modal="true" aria-label="制作礼品包">
    <header class="gift-head">
      <div>
        <h2>制作礼品包</h2>
        <p>把阅读器、当前数据库和图标打包成可以直接送人的文件。</p>
      </div>
      <button class="gift-close" type="button" aria-label="关闭" onclick={onClose}>×</button>
    </header>

    <div class="gift-body">
      <div class="gift-field">
        <span class="momo-label">格式</span>
        <div class="gift-formats">
          <button
            class="gift-format"
            class:is-active={format === 'windows'}
            type="button"
            onclick={() => (format = 'windows')}
          >
            <strong>Windows</strong>
            <span>单个 .exe</span>
          </button>
          <button
            class="gift-format"
            class:is-active={format === 'macos'}
            type="button"
            onclick={() => (format = 'macos')}
          >
            <strong>macOS</strong>
            <span>.app + zip</span>
          </button>
        </div>
      </div>

      <label class="gift-field">
        <span class="momo-label">礼品名字</span>
        <input class="momo-field" bind:value={name} placeholder="给对方显示的名字" />
      </label>

      <div class="gift-field">
        <span class="momo-label">图标</span>
        <div class="gift-icon-row">
          <div class="gift-icon-preview">
            {#if iconUrl}
              <img src={iconUrl} alt="" />
            {:else}
              <span>{loadingIcon ? '…' : '无'}</span>
            {/if}
          </div>
          <div class="gift-icon-actions">
            <p>{iconPath ? fileName(iconPath) : '默认使用应用图标'}</p>
            <div class="gift-inline">
              <button class="momo-btn momo-btn--sm" type="button" onclick={chooseIcon} disabled={busy || loadingIcon}>
                选择图片…
              </button>
              {#if iconPath}
                <button class="momo-btn momo-btn--sm momo-btn--ghost" type="button" onclick={resetIcon} disabled={busy || loadingIcon}>
                  恢复默认
                </button>
              {/if}
            </div>
            <p class="gift-hint">JPG / PNG / WebP 都可以，自动裁成方形并生成 ICO / ICNS。</p>
          </div>
        </div>
      </div>

      <div class="gift-field">
        <span class="momo-label">阅读器模板</span>
        <div class="gift-template">
          <div class="gift-template-path">
            {#if templateFor(format)}
              <span class="gift-ok">已找到</span>
              <span title={templateFor(format)}>{templateFor(format)}</span>
            {:else}
              <span class="gift-missing">未找到</span>
              <span>
                {format === 'windows'
                  ? '请选择 Windows 阅读器 exe'
                  : '请选择 macOS 构建产物里的 Scrapbook.app，或包含它的 zip'}
              </span>
            {/if}
          </div>
          <div class="gift-inline">
            <button class="momo-btn momo-btn--sm" type="button" onclick={chooseTemplate} disabled={busy}>
              选择文件…
            </button>
            {#if format === 'macos'}
              <button class="momo-btn momo-btn--sm momo-btn--ghost" type="button" onclick={chooseMacFolder} disabled={busy}>
                选择 .app 文件夹…
              </button>
            {/if}
          </div>
        </div>
        <p class="gift-hint">
          {#if format === 'windows'}
            生成单个 exe；文件图标和运行后的窗口图标都用所选图标（默认是应用图标）。
          {:else}
            生成 zip（内含改好名字和图标的 .app）；对方解压后右键「打开」一次，之后双击即可。
            {#if !isMacHost}
              在 Windows 上生成时需要先提供 macOS 的 Scrapbook.app（从 macOS 构建产物解压）。
            {/if}
          {/if}
        </p>
      </div>

      {#if error}
        <p class="gift-error">{error}</p>
      {/if}
    </div>

    <footer class="gift-foot">
      <div class="gift-size-hint">
        {format === 'windows' ? '≈ 阅读器 + 数据库' : '≈ 阅读器 + 数据库，zip 压缩后略小'}
      </div>
      <div class="gift-inline">
        <button class="momo-btn" type="button" onclick={onClose} disabled={busy}>取消</button>
        <button
          class="momo-btn momo-btn--primary"
          type="button"
          onclick={generate}
          disabled={busy || !templateFor(format) || !name.trim()}
        >
          {busy ? '正在生成…' : `生成 ${format === 'windows' ? '.exe' : '.zip'}`}
        </button>
      </div>
    </footer>
  </div>
</div>
