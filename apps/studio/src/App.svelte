<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import type {
    AlbumDetail,
    AlbumDraft,
    AlbumSummary,
    FontFamily,
    FontSelection,
    HomePhoto,
    MusicTrack,
    RecentDatabase,
    ScrapbookInfo,
    Settings,
  } from '@scrapbook/shared';
  import { formatBytes } from '@scrapbook/shared';
  import { fontFaceCss, fontVars, installFontFaces } from '@scrapbook/ui';
  import { api, fontUrl, imageUrl, isTauri } from './lib/tauri';
  import { seedBuiltinFonts, missingBuiltinLabels } from './lib/builtinFonts';
  import Welcome from './components/Welcome.svelte';
  import AlbumsPage from './components/AlbumsPage.svelte';
  import AlbumEditor from './components/AlbumEditor.svelte';
  import HomePhotosPage from './components/HomePhotosPage.svelte';
  import SettingsPage from './components/SettingsPage.svelte';
  import GiftDialog from './components/GiftDialog.svelte';
  import ExportDialog from './components/ExportDialog.svelte';

  type View = 'welcome' | 'albums' | 'editor' | 'home' | 'settings';

  let view = $state<View>('welcome');
  let info = $state<ScrapbookInfo | null>(null);
  let settings = $state<Settings | null>(null);
  let albums = $state<AlbumSummary[]>([]);
  let homePhotos = $state<HomePhoto[]>([]);
  let fonts = $state<FontFamily[]>([]);
  let music = $state<MusicTrack[]>([]);
  let detail = $state<AlbumDetail | null>(null);
  let recent = $state<RecentDatabase[]>([]);
  let dirty = $state(false);
  let busy = $state(false);
  let giftOpen = $state(false);
  let exportOpen = $state(false);
  let error = $state('');
  let toast = $state('');
  let editorRef = $state<any>();
  let settingsRef = $state<any>();
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  function fileName(path: string): string {
    return path.split(/[\\/]/).pop() || path;
  }

  function showToast(message: string, duration = 2600) {
    toast = message;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = ''), duration);
  }

  function showError(cause: unknown) {
    error = String(cause);
  }

  const previewStyle = $derived(settings ? fontVars(settings.fonts, fonts) : '');
  let installedFontKey = '';

  /** 已有的选择优先；如果指向已经被删掉的字体，就用这次检测到的默认值补上。 */
  function mergeFontSelection(
    existing: FontSelection,
    fallback: FontSelection,
    list: FontFamily[],
  ): FontSelection {
    const ids = new Set(list.map((font) => font.id));
    const pick = (id: number | null, alt: number | null) =>
      id != null && ids.has(id) ? id : alt;
    return {
      serif: pick(existing.serif, fallback.serif),
      display: pick(existing.display, fallback.display),
      sans: pick(existing.sans, fallback.sans),
      mono: pick(existing.mono, fallback.mono),
    };
  }

  function applyFontFaces(list: FontFamily[]) {
    const key = `${info?.path ?? ''}|${list.map((font) => `${font.id}:${font.faces.length}`).join(',')}`;
    if (key === installedFontKey) return;
    installedFontKey = key;
    installFontFaces(fontFaceCss(list, fontUrl));
  }

  async function refreshFonts(): Promise<FontFamily[]> {
    const list = await api.fonts();
    fonts = list;
    applyFontFaces(list);
    return list;
  }

  /** 给没有字体的数据库补上 Studio 默认字体，并把四个用途都指过去。 */
  async function ensureDefaultFonts(): Promise<Settings | null> {
    if (!settings) return null;
    try {
      const selection = await seedBuiltinFonts(fonts, (message) =>
        showToast(message, 3000),
      );
      const nextFonts = await api.fonts();
      const nextSettings = await api.settings();
      nextSettings.fonts = mergeFontSelection(nextSettings.fonts, selection, nextFonts);
      await api.saveSettings(nextSettings);
      await api.markFontsSeeded();
      settings = nextSettings;
      fonts = nextFonts;
      applyFontFaces(nextFonts);
      info = (await api.currentDatabase()) ?? info;
      showToast('默认字体已嵌入数据库');
      return nextSettings;
    } catch (cause) {
      showError(cause);
      return null;
    }
  }

  async function handleFontsChanged() {
    try {
      await refreshFonts();
      // 删除字体时 Rust 会顺手把 settings 里的引用清掉，这里同步回界面。
      settings = await api.settings();
      info = (await api.currentDatabase()) ?? info;
    } catch (cause) {
      showError(cause);
    }
  }

  function guardDirty(): boolean {
    if (!dirty) return true;
    const leave = window.confirm('有未保存的修改，确定离开吗？');
    if (leave) dirty = false;
    return leave;
  }

  async function refreshData() {
    if (!info) return;
    try {
      const [nextInfo, nextSettings, nextAlbums, nextHome, nextDetail, nextFonts, nextMusic] =
        await Promise.all([
          api.currentDatabase(),
          api.settings(),
          api.albums(),
          api.homePhotos(),
          detail ? api.album(detail.album.slug) : Promise.resolve(null),
          api.fonts(),
          api.music(),
        ]);
      if (nextInfo) info = nextInfo;
      settings = nextSettings;
      albums = nextAlbums;
      homePhotos = nextHome;
      fonts = nextFonts;
      music = nextMusic;
      applyFontFaces(nextFonts);
      if (nextDetail) detail = nextDetail;
    } catch (cause) {
      showError(cause);
    }
  }

  async function loadDatabase(path: string) {
    busy = true;
    error = '';
    try {
      let nextInfo = await api.openDatabase(path);
      installedFontKey = '';
      const nextSettings = await api.settings();
      const [nextAlbums, nextHome, nextMusic] = await Promise.all([
        api.albums(),
        api.homePhotos(),
        api.music(),
      ]);
      let nextFonts = await api.fonts();

      // 新建的库、以及改版前没有字体表的旧库：把 Studio 默认字体写进数据库。
      // 标记过 fonts_seeded 的库不再自动补，这样用户删除字体后不会被悄悄加回来。
      const alreadySeeded = await api.fontsSeeded().catch(() => true);
      if (!alreadySeeded) {
        let seededNow = true;
        if (missingBuiltinLabels(nextFonts).length > 0) {
          showToast('正在把默认字体写进数据库…', 8000);
          try {
            const selection = await seedBuiltinFonts(nextFonts, (message) =>
              showToast(message, 3000),
            );
            nextFonts = await api.fonts();
            nextSettings.fonts = mergeFontSelection(
              nextSettings.fonts,
              selection,
              nextFonts,
            );
            await api.saveSettings(nextSettings);
          } catch (cause) {
            seededNow = false;
            showError(cause);
          }
        }
        if (seededNow) {
          await api.markFontsSeeded();
          nextFonts = await api.fonts();
          nextInfo = (await api.currentDatabase()) ?? nextInfo;
        }
      }

      // 删过字体但没保存设置时，顺手把无效引用清掉。
      const validFontIds = new Set(nextFonts.map((font) => font.id));
      const cleaned = {
        serif: nextSettings.fonts.serif && validFontIds.has(nextSettings.fonts.serif)
          ? nextSettings.fonts.serif
          : null,
        display: nextSettings.fonts.display && validFontIds.has(nextSettings.fonts.display)
          ? nextSettings.fonts.display
          : null,
        sans: nextSettings.fonts.sans && validFontIds.has(nextSettings.fonts.sans)
          ? nextSettings.fonts.sans
          : null,
        mono: nextSettings.fonts.mono && validFontIds.has(nextSettings.fonts.mono)
          ? nextSettings.fonts.mono
          : null,
      };
      if (JSON.stringify(cleaned) !== JSON.stringify(nextSettings.fonts)) {
        nextSettings.fonts = cleaned;
        await api.saveSettings(nextSettings);
      }

      info = nextInfo;
      settings = nextSettings;
      albums = nextAlbums;
      homePhotos = nextHome;
      fonts = nextFonts;
      music = nextMusic;
      applyFontFaces(nextFonts);
      detail = null;
      dirty = false;
      view = 'albums';
      recent = [
        {
          path: nextInfo.path,
          title: nextInfo.title,
          subtitle: nextInfo.subtitle,
          openedAt: new Date().toISOString(),
        },
        ...recent.filter((item) => item.path !== nextInfo.path),
      ].slice(0, 12);
    } catch (cause) {
      showError(cause);
      if (!info) view = 'welcome';
    } finally {
      busy = false;
    }
  }

  async function openDatabaseDialog() {
    if (!guardDirty()) return;
    const selected = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: 'Scrapbook 数据库', extensions: ['scrapbook'] }],
    });
    if (typeof selected === 'string') await loadDatabase(selected);
  }

  async function createDatabaseDialog() {
    if (!guardDirty()) return;
    const path = await saveDialog({
      defaultPath: 'Scrapbook.scrapbook',
      filters: [{ name: 'Scrapbook 数据库', extensions: ['scrapbook'] }],
    });
    if (!path) return;
    busy = true;
    try {
      await api.createDatabase(path, true);
      await loadDatabase(path);
      showToast('新数据库已创建');
    } catch (cause) {
      showError(cause);
    } finally {
      busy = false;
    }
  }

  async function openAlbum(slug: string) {
    if (!guardDirty()) return;
    busy = true;
    error = '';
    try {
      detail = await api.album(slug);
      view = 'editor';
      dirty = false;
    } catch (cause) {
      showError(cause);
    } finally {
      busy = false;
    }
  }

  function backToAlbums() {
    if (!guardDirty()) return;
    view = 'albums';
    detail = null;
    dirty = false;
  }

  function switchView(next: View) {
    if (!info) return;
    if (!guardDirty()) return;
    view = next;
    if (next !== 'editor') detail = null;
    dirty = false;
  }

  async function createAlbum(input: { slug: string; title: string; date: string }) {
    const draft: AlbumDraft = {
      slug: input.slug,
      title: input.title || input.slug,
      publishedAt: input.date,
      description: '',
      body: '',
      draft: true,
      pinTop: 0,
      coverName: '',
      legacySlug: input.slug,
      extraJson: '{}',
    };
    await api.createAlbum(draft);
    await refreshData();
    await openAlbum(input.slug);
    showToast('页面已创建');
  }

  async function deleteAlbum(slug: string) {
    if (!window.confirm(`删除页面「${slug}」？照片和正文都会一起删掉。`)) return;
    try {
      await api.deleteAlbum(slug);
      if (detail?.album.slug === slug) {
        detail = null;
        view = 'albums';
      }
      await refreshData();
      showToast('页面已删除');
    } catch (cause) {
      showError(cause);
    }
  }

  async function saveCurrent() {
    if (view === 'editor') await editorRef?.save?.();
    else if (view === 'settings') await settingsRef?.save?.();
  }

  async function handleSaved(message = '已保存') {
    dirty = false;
    await refreshData();
    showToast(message);
  }

  async function openExportDialog() {
    if (!info) return;
    if (dirty) {
      if (!window.confirm('先保存当前修改再导出？')) return;
      await saveCurrent();
    }
    exportOpen = true;
  }

  async function openGiftDialog() {
    if (!info) return;
    if (dirty) {
      if (!window.confirm('先保存当前修改再制作礼品？')) return;
      await saveCurrent();
    }
    giftOpen = true;
  }

  async function revealDatabase() {
    try {
      await api.reveal();
    } catch (cause) {
      showError(cause);
    }
  }

  onMount(() => {
    let alive = true;
    const unlisteners: Array<() => void> = [];

    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 's') return;
      event.preventDefault();
      void saveCurrent();
    };
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (!dirty) return;
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('beforeunload', onBeforeUnload);

    (async () => {
      if (!isTauri) {
        view = 'welcome';
        return;
      }
      try {
        const startup = await api.startup();
        if (!alive) return;
        recent = startup.recent;
        const candidate = startup.path || startup.recent[0]?.path || '';
        if (candidate) {
          await loadDatabase(candidate);
        } else {
          view = 'welcome';
        }
      } catch (cause) {
        showError(cause);
        view = 'welcome';
      }

      try {
        unlisteners.push(
          await getCurrentWebview().onDragDropEvent((event) => {
            if (event.payload.type !== 'drop') return;
            const path = event.payload.paths.find((value) =>
              value.toLowerCase().endsWith('.scrapbook'),
            );
            if (path && guardDirty()) void loadDatabase(path);
          }),
        );
      } catch {}
    })();

    return () => {
      alive = false;
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('beforeunload', onBeforeUnload);
      for (const unlisten of unlisteners) unlisten();
      if (toastTimer) clearTimeout(toastTimer);
    };
  });
</script>

{#if view === 'welcome'}
  <Welcome
    {recent}
    {busy}
    onCreate={createDatabaseDialog}
    onOpen={openDatabaseDialog}
    onOpenRecent={(path) => {
      if (guardDirty()) void loadDatabase(path);
    }}
  />
{:else}
  <div class="studio">
    <aside class="sidebar">
      <div class="brand">
        <span class="brand-name">Scrapbook</span>
        <span class="brand-sub">Studio</span>
      </div>

      <nav class="nav">
        <button class="nav-item" class:is-active={view === 'albums'} type="button" onclick={() => switchView('albums')}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="7" height="7" rx="1.5" /><rect x="14" y="3" width="7" height="7" rx="1.5" /><rect x="3" y="14" width="7" height="7" rx="1.5" /><rect x="14" y="14" width="7" height="7" rx="1.5" /></svg>
          页面
          <span class="nav-count">{albums.length}</span>
        </button>
        <button class="nav-item" class:is-active={view === 'home'} type="button" onclick={() => switchView('home')}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2" /><circle cx="8.5" cy="9.5" r="1.5" /><path d="m4 17 5-4.5 4 3 3-2.5 4 4" /></svg>
          首页照片
          <span class="nav-count">{homePhotos.length}</span>
        </button>
        <button class="nav-item" class:is-active={view === 'settings'} type="button" onclick={() => switchView('settings')}>
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.7 1.7 0 0 0-1.87-.34 1.7 1.7 0 0 0-1 1.55V21a2 2 0 1 1-4 0v-.09a1.7 1.7 0 0 0-1.1-1.55 1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.7 1.7 0 0 0 4.6 15a1.7 1.7 0 0 0-1.55-1H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.6 9a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.6h.09A1.7 1.7 0 0 0 10 3.05V3a2 2 0 1 1 4 0v.09a1.7 1.7 0 0 0 1 1.55 1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.7 1.7 0 0 0 19.4 9v.09a1.7 1.7 0 0 0 1.55 1H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1Z" /></svg>
          站点设置
        </button>
      </nav>

      <div class="sidebar-foot">
        <div class="db-card">
          <div class="db-title">{info?.title || '未命名'}</div>
          <div class="db-path" title={info?.path || ''}>{info ? fileName(info.path) : ''}</div>
          <div class="db-size">{info ? formatBytes(info.sizeBytes) : ''}</div>
        </div>
        <button class="momo-btn momo-btn--sm sidebar-btn" type="button" onclick={openExportDialog} disabled={!info}>导出数据库</button>
        <button class="momo-btn momo-btn--sm sidebar-btn" type="button" onclick={openGiftDialog} disabled={!info} title="生成 Windows exe 或 macOS zip 礼品包">制作礼品包</button>
        <button class="momo-btn momo-btn--sm sidebar-btn" type="button" onclick={createDatabaseDialog}>新建数据库</button>
        <button class="momo-btn momo-btn--sm sidebar-btn" type="button" onclick={openDatabaseDialog}>打开数据库</button>
        <button class="momo-btn momo-btn--sm momo-btn--ghost sidebar-btn" type="button" onclick={revealDatabase} disabled={!info}>在文件夹中显示</button>
      </div>
    </aside>

    <section class="workspace">
      <header class="workspace-head">
        <div class="crumb">
          {#if view === 'albums'}
            页面
            <span class="crumb-count">{albums.length}</span>
          {:else if view === 'editor' && detail}
            <button class="crumb-link" type="button" onclick={backToAlbums}>页面</button>
            <span class="crumb-sep">/</span>
            <span>{detail.album.title}</span>
            {#if detail.album.draft}<span class="badge badge--draft">草稿</span>{/if}
          {:else if view === 'home'}
            首页照片
          {:else if view === 'settings'}
            站点设置
          {/if}
        </div>

        <div class="head-actions">
          {#if dirty}<span class="dirty-dot" title="有未保存的修改"></span>{/if}
          {#if view === 'editor' || view === 'settings'}
            <button class="momo-btn momo-btn--sm" type="button" disabled={!dirty} onclick={saveCurrent}>
              保存 <kbd>Ctrl S</kbd>
            </button>
          {/if}
          <button class="momo-btn momo-btn--sm" type="button" onclick={openExportDialog} disabled={!info}>导出</button>
          <button class="momo-btn momo-btn--sm momo-btn--ghost" type="button" onclick={openDatabaseDialog}>打开…</button>
        </div>
      </header>

      <div class="workspace-body">
        {#if view === 'albums'}
          <AlbumsPage
            {albums}
            {imageUrl}
            onOpen={openAlbum}
            onCreate={createAlbum}
            onDelete={deleteAlbum}
          />
        {:else if view === 'editor' && detail && settings}
          {#key detail.album.slug}
            <AlbumEditor
              bind:this={editorRef}
              {detail}
              {settings}
              {imageUrl}
              {previewStyle}
              onRefresh={refreshData}
              onSaved={handleSaved}
              onDirtyChange={(value: boolean) => (dirty = value)}
              onError={showError}
            />
          {/key}
        {:else if view === 'home' && info}
          <HomePhotosPage
            {homePhotos}
            {imageUrl}
            onRefresh={refreshData}
            onError={showError}
            onToast={showToast}
          />
        {:else if view === 'settings' && settings}
          <SettingsPage
            bind:this={settingsRef}
            {settings}
            {homePhotos}
            {fonts}
            {music}
            canRestoreDefaults={missingBuiltinLabels(fonts).length > 0}
            {imageUrl}
            onSaved={handleSaved}
            onDirtyChange={(value: boolean) => (dirty = value)}
            onError={showError}
            onToast={showToast}
            onFontsChanged={handleFontsChanged}
            onEnsureDefaults={ensureDefaultFonts}
            onMusicChanged={async () => {
              music = await api.music();
            }}
          />
        {/if}
      </div>
    </section>
  </div>
{/if}

{#if giftOpen && info && settings}
  <GiftDialog
    {info}
    {settings}
    onClose={() => (giftOpen = false)}
    onCreated={(result) => {
      giftOpen = false;
      if (result.warning) {
        showToast(`已生成 ${fileName(result.path)}（${formatBytes(result.size)}）· ${result.warning}`, 9000);
      } else {
        showToast(`已生成 ${fileName(result.path)}（${formatBytes(result.size)}）`);
      }
    }}
  />
{/if}

{#if exportOpen && info}
  <ExportDialog
    {info}
    onClose={() => (exportOpen = false)}
    onExported={(path) => {
      exportOpen = false;
      showToast(`已导出到 ${fileName(path)}`);
    }}
  />
{/if}

{#if error}
  <div class="studio-error" role="alert">
    <span>{error}</span>
    <button type="button" onclick={() => (error = '')}>关闭</button>
  </div>
{/if}

{#if toast}
  <div class="studio-toast" role="status">{toast}</div>
{/if}

{#if busy}
  <div class="busy-bar" aria-hidden="true"></div>
{/if}
