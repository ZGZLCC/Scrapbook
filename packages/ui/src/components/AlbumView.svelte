<script lang="ts">
  import { onMount } from 'svelte';
  import type { AlbumDetail, ImageSize, Settings } from '@scrapbook/shared';
  import { formatDate } from '@scrapbook/shared';
  import { renderBody } from '../markdown';
  import Lightbox from './Lightbox.svelte';

  let {
    detail,
    settings,
    imageUrl,
    onBack,
    onOpenAlbum,
  }: {
    detail: AlbumDetail;
    settings: Settings;
    imageUrl: (hash: string, size: ImageSize) => string;
    onBack: () => void;
    onOpenAlbum: (slug: string) => void;
  } = $props();

  let bodyEl = $state<HTMLElement>();
  let lightbox = $state<any>();

  const html = $derived.by(() => {
    const byFilename = new Map(detail.photos.map((photo) => [photo.filename, photo]));
    return renderBody(detail.body, {
      title: detail.album.title,
      imageUrl,
      lqip: settings.theme.lqip,
      resolvePhoto: (filename) => {
        const photo = byFilename.get(filename);
        if (!photo) return undefined;
        return {
          filename: photo.filename,
          hash: photo.blobHash,
          width: photo.width,
          height: photo.height,
          color: photo.color,
          kind: photo.kind,
          mime: photo.mime,
          duration: photo.duration,
        };
      },
    });
  });

  function onBodyClick(event: MouseEvent) {
    const target = (event.target as HTMLElement).closest('[data-full]') as HTMLElement | null;
    if (!target || !bodyEl?.contains(target)) return;
    event.preventDefault();
    const nodes = Array.from(bodyEl.querySelectorAll<HTMLElement>('[data-full]'));
    const items = nodes.map((node) => {
      const img = node.querySelector('img');
      return {
        full: node.dataset.full || img?.getAttribute('src') || '',
        thumb: img?.getAttribute('src') || '',
        caption: node.dataset.caption || '',
        alt: img?.getAttribute('alt') || '',
      };
    });
    lightbox?.open(items, nodes.indexOf(target));
  }

  onMount(() => {
    window.scrollTo({ top: 0, behavior: 'auto' });
  });
</script>

<main class="page-main">
  <div class="page-shell">
    <article class="entry">
      <div class="page-intro">
        <div>
          <button class="page-intro-back" type="button" onclick={onBack}>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <polyline points="15 18 9 12 15 6" />
            </svg>
            全部
          </button>
          <h1>{detail.album.title}</h1>
          {#if detail.album.description}
            <p class="album-card-desc" style="margin-top:4px">{detail.album.description}</p>
          {/if}
        </div>

        <div class="page-intro-meta">
          {#if detail.album.publishedAt}<span>{formatDate(detail.album.publishedAt)}</span>{/if}
          {#if settings.album.showCount && detail.album.refCount > 0}
            <span>共 {detail.album.refCount} 张</span>
          {/if}
        </div>
      </div>

      <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
      <div
        class="album-body"
        bind:this={bodyEl}
        onclick={onBodyClick}
        data-hover={settings.album.hover}
        style={`--album-radius:${settings.album.radius};--collage-gap:${settings.album.gap}`}
      >
        {@html html}
      </div>

      <nav class="entry-nav" aria-label="相册翻页">
        {#if detail.older}
          <button class="entry-nav-link" type="button" onclick={() => onOpenAlbum(detail.older!.slug)}>
            <span class="entry-nav-label">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="15 18 9 12 15 6" /></svg>
              更早
            </span>
            <span class="entry-nav-title">{detail.older.title}</span>
          </button>
        {:else}
          <span class="entry-nav-empty"></span>
        {/if}

        {#if detail.newer}
          <button class="entry-nav-link entry-nav-link--next" type="button" onclick={() => onOpenAlbum(detail.newer!.slug)}>
            <span class="entry-nav-label">
              更新
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 18 15 12 9 6" /></svg>
            </span>
            <span class="entry-nav-title">{detail.newer.title}</span>
          </button>
        {/if}
      </nav>
    </article>
  </div>
</main>

<Lightbox bind:this={lightbox} settings={settings.viewer} />
