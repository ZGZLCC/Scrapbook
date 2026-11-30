<script lang="ts">
  import { onMount } from 'svelte';
  import type { AlbumDetail, ImageSize, Settings } from '@scrapbook/shared';
  import { formatDate } from '@scrapbook/shared';
  import { renderBody } from '../markdown';
  import { reveal } from '../actions';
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
    onOpenAlbum: (slug: string, direction?: 'forward' | 'back') => void;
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

  /** 页面墙从新到旧时，阅读顺序的「下一篇」是更早的页面；旧到新时反过来。 */
  const newestFirst = $derived(settings.wall.sort !== 'oldest');
  const backLink = $derived(newestFirst ? detail.newer : detail.older);
  const forwardLink = $derived(newestFirst ? detail.older : detail.newer);
  const backLabel = $derived(newestFirst ? '更新' : '更早');
  const forwardLabel = $derived(newestFirst ? '更早' : '更新');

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

<main class="page-main" class:no-aos={!settings.theme.aos}>
  <div class="page-shell">
    <article class="entry">
      <div class="page-intro">
        <div>
          <button class="page-intro-back" type="button" onclick={onBack}>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M19 12H5" />
              <path d="m12 19-7-7 7-7" />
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

      <nav class="entry-nav" aria-label="页面翻页" use:reveal={{ kind: 'rise' }}>
        {#if backLink}
          <button class="entry-nav-link" type="button" onclick={() => onOpenAlbum(backLink.slug, 'back')}>
            <span class="entry-nav-label">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 12H5" /><path d="m12 19-7-7 7-7" /></svg>
              {backLabel}
            </span>
            <span class="entry-nav-title">{backLink.title}</span>
          </button>
        {:else}
          <span class="entry-nav-empty"></span>
        {/if}

        {#if forwardLink}
          <button class="entry-nav-link entry-nav-link--next" type="button" onclick={() => onOpenAlbum(forwardLink.slug, 'forward')}>
            <span class="entry-nav-label">
              {forwardLabel}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14" /><path d="m12 5 7 7-7 7" /></svg>
            </span>
            <span class="entry-nav-title">{forwardLink.title}</span>
          </button>
        {:else}
          <span class="entry-nav-empty"></span>
        {/if}
      </nav>
    </article>
  </div>
</main>

<Lightbox bind:this={lightbox} settings={settings.viewer} />
