<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import type {
    AlbumDetail,
    AlbumSummary,
    FontFamily,
    HomePhoto,
    MusicTrack,
    RecentDatabase,
    ScrapbookInfo,
    Settings,
  } from '@scrapbook/shared';
  import { AlbumView, Footer, Header, HomeView, applyRootFonts, pageTransition, resetRootFonts } from '@scrapbook/ui';
  import { api, fontUrl, imageUrl, isTauri } from './lib/tauri';
  import { nextTrackIndex } from './lib/music';

  type Mode = 'loading' | 'welcome' | 'home' | 'album';

  let mode = $state<Mode>('loading');
  let info = $state<ScrapbookInfo | null>(null);
  let settings = $state<Settings | null>(null);
  let albums = $state<AlbumSummary[]>([]);
  let homePhotos = $state<HomePhoto[]>([]);
  let fonts = $state<FontFamily[]>([]);
  let detail = $state<AlbumDetail | null>(null);
  let recent = $state<RecentDatabase[]>([]);
  let page = $state(1);
  let menuOpen = $state(false);
  let gift = $state(false);
  let error = $state('');
  let busy = $state(false);
  let returnScroll = 0;

  // 背景音乐：音频从数据库里取，播放器跨页面常驻，只有用户暂停才停。
  let tracks = $state<MusicTrack[]>([]);
  let musicPlaying = $state(false);
  let musicTitle = $state('');
  let audio: HTMLAudioElement | null = null;
  let musicMode = 'random';
  let musicFixedId: number | null = null;
  let musicIndex = -1;
  let wantMusic = false;
  let autoplayArmed = false;

  function pickIndex(current: number, first: boolean): number {
    const fixed = tracks.findIndex((track) => track.id === musicFixedId);
    return nextTrackIndex(tracks.length, musicMode, fixed, current, first);
  }

  function playTrack(index: number) {
    if (!audio || index < 0) return;
    const track = tracks[index];
    if (!track) {
      stopMusic();
      return;
    }
    musicIndex = index;
    musicTitle = track.filename;
    audio.src = imageUrl(track.blobHash, 'full');
    void audio
      .play()
      .then(() => (musicPlaying = true))
      .catch(() => armAutoplay());
  }

  /** 浏览器的自动播放拦截：等用户下一次点击或按键再接着放。 */
  function armAutoplay() {
    if (autoplayArmed) return;
    autoplayArmed = true;
    const retry = () => {
      autoplayArmed = false;
      window.removeEventListener('pointerdown', retry);
      window.removeEventListener('keydown', retry);
      if (wantMusic && audio && !musicPlaying) {
        void audio.play().then(() => (musicPlaying = true)).catch(() => {});
      }
    };
    window.addEventListener('pointerdown', retry, { once: true });
    window.addEventListener('keydown', retry, { once: true });
  }

  function startMusic() {
    if (!tracks.length || !audio) return;
    wantMusic = true;
    playTrack(pickIndex(-1, true));
  }

  function stopMusic() {
    wantMusic = false;
    audio?.pause();
    musicPlaying = false;
  }

  function setupMusic(nextSettings: Settings, nextTracks: MusicTrack[]) {
    stopMusic();
    if (audio) audio.removeAttribute('src');
    musicPlaying = false;
    musicIndex = -1;
    musicTitle = '';
    tracks = nextTracks;
    musicMode = nextSettings.music?.mode || 'random';
    musicFixedId = nextSettings.music?.fixedId ?? null;
    if (tracks.length > 0) startMusic();
  }

  function toggleMusic() {
    if (!audio || !tracks.length) return;
    if (musicPlaying) {
      stopMusic();
      return;
    }
    wantMusic = true;
    if (!audio.getAttribute('src')) {
      playTrack(pickIndex(-1, true));
    } else {
      void audio.play().then(() => (musicPlaying = true)).catch(() => armAutoplay());
    }
  }

  const orderedAlbums = $derived(
    settings?.wall?.sort === 'oldest' ? [...albums].reverse() : albums,
  );
  const perPage = $derived(Math.max(1, settings?.wall?.perPage ?? 12));
  const totalPages = $derived(Math.max(1, Math.ceil(orderedAlbums.length / perPage)));
  const safePage = $derived(Math.min(page, totalPages));
  const pageAlbums = $derived(
    orderedAlbums.slice((safePage - 1) * perPage, safePage * perPage),
  );
  const photoCount = $derived(albums.reduce((sum, album) => sum + album.refCount, 0));
  const title = $derived(settings?.title || info?.title || 'Scrapbook');
  const subtitle = $derived(settings?.subtitle || info?.subtitle || '');

  const darkQuery =
    typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)') : null;
  let themeMode = 'system';

  /** 阅读器没有主题开关：把数据库里的 system / light / dark 解析成实际主题。 */
  function applyTheme(mode: string | undefined) {
    themeMode = mode === 'light' || mode === 'dark' ? mode : 'system';
    const dark = themeMode === 'dark' || (themeMode === 'system' && !!darkQuery?.matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  }

  function fileName(path: string): string {
    return path.split(/[\\/]/).pop() || path;
  }

  async function openDatabase(path: string, isGift = false) {
    if (!path) return;
    busy = true;
    error = '';
    try {
      const nextInfo = await api.openDatabase(path, isGift);
      const [nextSettings, nextAlbums, nextHome, nextFonts, nextMusic] = await Promise.all([
        api.settings(),
        api.albums(),
        api.homePhotos(),
        api.fonts(),
        api.music(),
      ]);
      busy = false;
      await pageTransition('forward', async () => {
        applyTheme(nextSettings.theme.mode);
        await applyRootFonts(nextSettings.fonts, nextFonts, fontUrl);
        info = nextInfo;
        settings = nextSettings;
        albums = nextAlbums;
        homePhotos = nextHome;
        fonts = nextFonts;
        page = 1;
        detail = null;
        mode = 'home';
        menuOpen = false;
        gift = isGift;
        setupMusic(nextSettings, nextMusic);
        if (isGift) {
          recent = [];
        } else {
          recent = [
            {
              path: nextInfo.path,
              title: nextInfo.title,
              subtitle: nextInfo.subtitle,
              openedAt: new Date().toISOString(),
            },
            ...recent.filter((item) => item.path !== nextInfo.path),
          ].slice(0, 12);
        }
        await tick();
        window.scrollTo(0, 0);
      });
    } catch (cause) {
      error = String(cause);
      if (!info) {
        gift = false;
        mode = 'welcome';
      }
    } finally {
      busy = false;
    }
  }

  async function openAlbum(slug: string, direction: 'forward' | 'back' = 'forward') {
    if (!settings) return;
    if (mode === 'home') returnScroll = window.scrollY;
    busy = true;
    error = '';
    try {
      const nextDetail = await api.album(slug);
      busy = false;
      await pageTransition(direction, async () => {
        detail = nextDetail;
        mode = 'album';
        await tick();
        window.scrollTo(0, 0);
      });
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  async function backToWall() {
    await pageTransition('back', async () => {
      mode = 'home';
      detail = null;
      await tick();
      window.scrollTo(0, returnScroll);
    });
  }

  async function goHome() {
    if (mode === 'album') {
      await pageTransition('back', async () => {
        mode = 'home';
        detail = null;
        page = 1;
        await tick();
        window.scrollTo(0, 0);
      });
      return;
    }
    if (safePage !== 1) {
      await changePage(1);
    } else {
      window.scrollTo({ top: 0, behavior: 'smooth' });
    }
  }

  async function changePage(next: number) {
    const target = Math.max(1, Math.min(totalPages, next));
    if (target === safePage) return;
    const direction = target > safePage ? 'forward' : 'back';
    await pageTransition(direction, async () => {
      page = target;
      await tick();
      window.scrollTo(0, 0);
    });
  }

  async function chooseDatabase() {
    const selected = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: 'Scrapbook 数据库', extensions: ['scrapbook'] }],
    });
    if (typeof selected === 'string') await openDatabase(selected);
  }

  async function reveal() {
    try {
      await api.reveal();
    } catch (cause) {
      error = String(cause);
    }
  }

  async function closeDatabase() {
    try {
      await api.closeDatabase();
    } catch {}
    await pageTransition('back', async () => {
      applyTheme('system');
      resetRootFonts();
      stopMusic();
      tracks = [];
      info = null;
      settings = null;
      albums = [];
      homePhotos = [];
      fonts = [];
      detail = null;
      page = 1;
      mode = 'welcome';
      gift = false;
      menuOpen = false;
      await tick();
      window.scrollTo(0, 0);
    });
  }

  onMount(() => {
    let alive = true;
    const unlisteners: Array<() => void> = [];

    audio = new Audio();
    audio.preload = 'auto';
    audio.volume = 0.7;
    audio.addEventListener('play', () => (musicPlaying = true));
    audio.addEventListener('pause', () => (musicPlaying = false));
    audio.addEventListener('ended', () => {
      if (!wantMusic) return;
      playTrack(pickIndex(musicIndex, false));
    });
    audio.addEventListener('error', () => (musicPlaying = false));

    applyTheme('system');
    const onSchemeChange = () => {
      if (themeMode === 'system') applyTheme('system');
    };
    darkQuery?.addEventListener?.('change', onSchemeChange);

    (async () => {
      if (!isTauri) {
        mode = 'welcome';
        return;
      }
      try {
        const startup = await api.startup();
        if (!alive) return;
        recent = startup.recent;
        if (startup.gift && startup.path) {
          await openDatabase(startup.path, true);
        } else {
          const candidate = startup.path || startup.recent[0]?.path || '';
          if (candidate) {
            await openDatabase(candidate);
          } else {
            mode = 'welcome';
          }
        }
      } catch (cause) {
        error = String(cause);
        mode = 'welcome';
      }

      try {
        unlisteners.push(
          await listen<string>('open-database', (event) => {
            void openDatabase(event.payload);
          }),
        );
      } catch {}

      try {
        unlisteners.push(
          await listen<string>('open-gift', (event) => {
            gift = true;
            void openDatabase(event.payload, true);
          }),
        );
      } catch {}

      try {
        unlisteners.push(
          await getCurrentWebview().onDragDropEvent((event) => {
            if (event.payload.type !== 'drop') return;
            const path = event.payload.paths.find((value) =>
              value.toLowerCase().endsWith('.scrapbook'),
            );
            if (path) void openDatabase(path);
          }),
        );
      } catch {}
    })();

    return () => {
      alive = false;
      stopMusic();
      audio = null;
      darkQuery?.removeEventListener?.('change', onSchemeChange);
      for (const unlisten of unlisteners) unlisten();
    };
  });
</script>

<div class="site-root">
  {#if mode === 'home' || mode === 'album'}
    <Header {title} {subtitle} onHome={goHome}>
      {#if tracks.length > 0}
        <button
          class="header-btn music-btn"
          type="button"
          aria-label={musicPlaying ? '暂停背景音乐' : '播放背景音乐'}
          aria-pressed={musicPlaying}
          title={musicPlaying
            ? `暂停背景音乐${musicTitle ? `：${musicTitle}` : ''}`
            : `播放背景音乐${musicTitle ? `：${musicTitle}` : ''}`}
          onclick={toggleMusic}
        >
          {#if musicPlaying}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
              <path d="M9 5v14M15 5v14" />
            </svg>
          {:else}
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 18V5l11-2v13" />
              <circle cx="6" cy="18" r="3" />
              <circle cx="17" cy="16" r="3" />
            </svg>
          {/if}
        </button>
      {/if}
      {#if !gift}
      <div class="db-menu-wrap">
        <button
          class="header-btn"
          type="button"
          aria-label="数据库菜单"
          aria-expanded={menuOpen}
          onclick={() => (menuOpen = !menuOpen)}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <ellipse cx="12" cy="5" rx="7" ry="3" />
            <path d="M5 5v6c0 1.7 3.1 3 7 3s7-1.3 7-3V5" />
            <path d="M5 11v6c0 1.7 3.1 3 7 3s7-1.3 7-3v-6" />
          </svg>
        </button>

        {#if menuOpen}
          <button class="menu-scrim" type="button" aria-label="关闭菜单" onclick={() => (menuOpen = false)}></button>
          <div class="db-menu momo-menu">
            <button class="db-action" type="button" onclick={chooseDatabase}>打开数据库…</button>
            <button class="db-action" type="button" onclick={reveal}>在文件夹中显示</button>

            {#if recent.length > 0}
              <div class="db-menu-label">最近</div>
              {#each recent as item (item.path)}
                <button
                  class="db-recent"
                  class:is-active={item.path === info?.path}
                  type="button"
                  onclick={() => openDatabase(item.path)}
                >
                  <span class="db-recent-title">{item.title || fileName(item.path)}</span>
                  <span class="db-recent-path">{fileName(item.path)}</span>
                </button>
              {/each}
            {/if}

            <div class="db-menu-sep"></div>
            <button class="db-action db-action--muted" type="button" onclick={closeDatabase}>关闭数据库</button>
          </div>
        {/if}
      </div>
      {/if}
    </Header>
  {/if}

  {#if mode === 'welcome'}
    <main class="welcome">
      <div class="welcome-card">
        <div class="welcome-mark" aria-hidden="true">
          <span></span><span></span><span></span>
        </div>
        <h1>Scrapbook</h1>
        <p class="welcome-sub">把照片和文字装进一个文件。</p>
        <button class="momo-btn momo-btn--primary momo-btn--lg" type="button" onclick={chooseDatabase}>
          打开数据库
        </button>
        <p class="welcome-hint">把 <code>.scrapbook</code> 文件拖进来也可以</p>

        {#if recent.length > 0}
          <div class="welcome-recent">
            <div class="welcome-label">最近打开</div>
            {#each recent as item (item.path)}
              <button class="welcome-recent-item" type="button" onclick={() => openDatabase(item.path)}>
                <span class="welcome-recent-title">{item.title || fileName(item.path)}</span>
                <span class="welcome-recent-path">{item.path}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </main>
  {:else if mode === 'home' && settings}
    {#key info?.path}
      <HomeView
        {settings}
        albums={pageAlbums}
        {homePhotos}
        {imageUrl}
        page={safePage}
        {totalPages}
        onOpenAlbum={openAlbum}
        onPageChange={changePage}
      />
    {/key}
  {:else if mode === 'album' && detail && settings}
    {#key detail.album.slug}
      <AlbumView {detail} {settings} {imageUrl} onBack={backToWall} onOpenAlbum={openAlbum} />
    {/key}
  {:else if mode === 'loading'}
    <div class="boot">
      <span class="boot-dot"></span>
      正在打开…
    </div>
  {/if}

  {#if mode === 'home' || mode === 'album'}
    <Footer {title} albumCount={albums.length} {photoCount} />
  {/if}
</div>

{#if error}
  <div class="toast" role="alert">
    <span>{error}</span>
    <button type="button" onclick={() => (error = '')}>关闭</button>
  </div>
{/if}

{#if busy}
  <div class="busy-bar" aria-hidden="true"></div>
{/if}
