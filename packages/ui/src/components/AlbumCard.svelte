<script lang="ts">
  import type { AlbumSummary, ImageSize } from '@scrapbook/shared';
  import { formatDate } from '@scrapbook/shared';
  import { reveal } from '../actions';

  let {
    album,
    index = 0,
    imageUrl,
    onOpen,
    coverFit = 'natural',
    showDate = true,
    showCount = true,
    showDescription = true,
    lqip = true,
  }: {
    album: AlbumSummary;
    index?: number;
    imageUrl: (hash: string, size: ImageSize) => string;
    onOpen: (slug: string) => void;
    coverFit?: 'natural' | 'crop' | string;
    showDate?: boolean;
    showCount?: boolean;
    showDescription?: boolean;
    lqip?: boolean;
  } = $props();

  const isText = $derived(album.photoCount === 0 || album.refCount === 0 || !album.coverHash);
  const cover = $derived(album.coverHash ? imageUrl(album.coverHash, 'thumb') : null);
  const crop = $derived(coverFit === 'crop');
  const coverRatio = $derived.by(() => {
    if (crop) return 4 / 3;
    if (!album.coverWidth || !album.coverHeight) return 4 / 3;
    const ratio = album.coverWidth / album.coverHeight;
    return Math.min(1.9, Math.max(0.6, ratio));
  });
</script>

<a
  class="album-card"
  class:album-card--text={isText}
  href={`#/album/${album.slug}`}
  id={`album-${album.slug}`}
  data-reveal="pop"
  use:reveal={{ delay: Math.min(index, 8) * 45 }}
  onclick={(event) => {
    event.preventDefault();
    onOpen(album.slug);
  }}
  aria-label={isText ? album.title : `${album.title}，${album.refCount} 张照片`}
>
  {#if cover && !isText}
    <div
      class="album-card-media"
      style={`--cover-ratio:${coverRatio};--cover-fit:${crop ? 'cover' : 'contain'};${lqip && album.coverHash
        ? `background-image:url(${imageUrl(album.coverHash, 'preview')});background-size:cover;background-position:center`
        : ''}`}
    >
      <img
        src={cover}
        alt={album.title}
        loading={index < 4 ? 'eager' : 'lazy'}
        decoding="async"
        draggable="false"
      />
    </div>
  {/if}

  <div class="album-card-body">
    {#if isText && album.publishedAt}
      <div class="album-card-kicker">{formatDate(album.publishedAt)}</div>
    {/if}
    <h2 class="album-card-title">{album.title}</h2>

    {#if showDescription && album.description}
      <p class="album-card-desc">{album.description}</p>
    {/if}
    {#if isText && showDescription && album.excerpt}
      <p class="album-card-excerpt">{album.excerpt}</p>
    {/if}

    {#if showDate || showCount}
      <div class="album-card-meta">
        {#if !isText && showDate && album.publishedAt}<span>{formatDate(album.publishedAt)}</span>{/if}
        {#if isText}
          {#if showDate && album.publishedAt}<span>{formatDate(album.publishedAt)}</span>{/if}
          <span>{album.excerpt.length} 字</span>
        {:else if showCount}
          <span>{album.refCount} 张</span>
        {/if}
      </div>
    {/if}
  </div>
</a>
