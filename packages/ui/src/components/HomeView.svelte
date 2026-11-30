<script lang="ts">
  import type { AlbumSummary, HomePhoto, ImageSize, Settings } from '@scrapbook/shared';
  import { masonry } from '../actions';
  import Hero from './Hero.svelte';
  import AlbumCard from './AlbumCard.svelte';
  import Pager from './Pager.svelte';

  let {
    settings,
    albums,
    homePhotos,
    imageUrl,
    page = 1,
    totalPages = 1,
    onOpenAlbum,
    onPageChange,
  }: {
    settings: Settings;
    albums: AlbumSummary[];
    homePhotos: HomePhoto[];
    imageUrl: (hash: string, size: ImageSize) => string;
    page?: number;
    totalPages?: number;
    onOpenAlbum: (slug: string) => void;
    onPageChange: (page: number) => void;
  } = $props();

  const hasHero = $derived(settings.hero.enable && homePhotos.length > 0);
  const showIntro = $derived(hasHero && page === 1);

  function explore() {
    document.getElementById('home-wall')?.scrollIntoView({
      behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
    });
  }

  $effect(() => {
    if (!settings.wall.keyboardPaging) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
      if (document.body.classList.contains('is-locked')) return;
      const active = document.activeElement;
      if (active instanceof HTMLElement && /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName)) return;
      if (event.key === 'ArrowLeft' && page > 1) {
        event.preventDefault();
        onPageChange(page - 1);
      } else if (event.key === 'ArrowRight' && page < totalPages) {
        event.preventDefault();
        onPageChange(page + 1);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });
</script>

{#if hasHero}
  <Hero photos={homePhotos} {settings} {imageUrl} intro={showIntro} onExplore={explore} />
{/if}

<main class="page-main" class:page-main--hero={showIntro} class:no-aos={!settings.theme.aos}>
  <div class="page-shell">
    <div id="home-wall" class="home-wall">
      {#if albums.length === 0}
        <div class="empty-state">
          <p>还没有页面。</p>
          <p>打开 Scrapbook Studio，新建页面、放几张照片，再导出数据库。</p>
        </div>
      {:else}
        {#key page}
          <div
            class="wall"
            use:masonry
            style={`--cols:${settings.wall.columns};--gap:${settings.wall.gap};--radius:${settings.wall.radius}`}
          >
            {#each albums as album, index (album.slug)}
              <AlbumCard
                {album}
                {index}
                {imageUrl}
                onOpen={onOpenAlbum}
                coverFit={settings.wall.coverFit}
                showDate={settings.wall.showDate}
                showCount={settings.wall.showCount}
                showDescription={settings.wall.showDescription}
                lqip={settings.theme.lqip}
              />
            {/each}
          </div>
        {/key}
      {/if}

      <Pager
        current={page}
        total={totalPages}
        pager={settings.wall.pager}
        onPage={(next) => onPageChange(next)}
      />
    </div>
  </div>
</main>
