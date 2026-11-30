<script lang="ts">
  import type { AlbumSummary, ImageSize } from '@scrapbook/shared';
  import { formatDate } from '@scrapbook/shared';

  let {
    albums,
    imageUrl,
    onOpen,
    onCreate,
    onDelete,
  }: {
    albums: AlbumSummary[];
    imageUrl: (hash: string, size: ImageSize) => string;
    onOpen: (slug: string) => void;
    onCreate: (input: { slug: string; title: string; date: string }) => Promise<void>;
    onDelete: (slug: string) => void;
  } = $props();

  const pad = (value: number) => String(value).padStart(2, '0');

  function today(): string {
    const now = new Date();
    return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
  }

  function suggestSlug(): string {
    const now = new Date();
    const base = `${String(now.getFullYear()).slice(2)}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
    let candidate = base;
    let index = 2;
    while (albums.some((album) => album.slug === candidate)) {
      candidate = `${base}-${index++}`;
    }
    return candidate;
  }

  let query = $state('');
  let creating = $state(false);
  let slug = $state(suggestSlug());
  let title = $state('');
  let date = $state(today());
  let formError = $state('');
  let submitting = $state(false);

  const filtered = $derived(
    query.trim()
      ? albums.filter((album) =>
          `${album.title} ${album.slug} ${album.description}`.toLowerCase().includes(query.trim().toLowerCase()),
        )
      : albums,
  );

  function openCreate() {
    slug = suggestSlug();
    title = '';
    date = today();
    formError = '';
    creating = true;
  }

  async function submit() {
    const cleanSlug = slug.trim();
    const cleanTitle = title.trim();
    if (!cleanSlug) {
      formError = '页面名不能为空';
      return;
    }
    if (albums.some((album) => album.slug === cleanSlug)) {
      formError = '这个页面名已经存在';
      return;
    }
    submitting = true;
    formError = '';
    try {
      await onCreate({ slug: cleanSlug, title: cleanTitle || cleanSlug, date });
      creating = false;
    } catch (cause) {
      formError = String(cause);
    } finally {
      submitting = false;
    }
  }
</script>

<div class="albums-page">
  <div class="page-toolbar">
    <div class="search-box">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><line x1="20" y1="20" x2="16.2" y2="16.2" /></svg>
      <input class="search-input" type="search" placeholder="搜索标题、路径…" bind:value={query} />
    </div>
    <button class="momo-btn momo-btn--primary" type="button" onclick={openCreate}>
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><line x1="12" y1="5" x2="12" y2="19" /><line x1="5" y1="12" x2="19" y2="12" /></svg>
      新建页面
    </button>
  </div>

  {#if creating}
    <form class="new-panel" onsubmit={(event) => { event.preventDefault(); void submit(); }}>
      <div class="new-fields">
        <label class="field">
          <span class="momo-label">页面名（文件夹名）</span>
          <input class="momo-field" bind:value={slug} placeholder="25-05-04" />
        </label>
        <label class="field">
          <span class="momo-label">标题</span>
          <input class="momo-field" bind:value={title} placeholder="可以稍后再写" />
        </label>
        <label class="field field--date">
          <span class="momo-label">日期</span>
          <input class="momo-field" type="date" bind:value={date} />
        </label>
      </div>
      {#if formError}<p class="form-error">{formError}</p>{/if}
      <div class="new-actions">
        <button class="momo-btn" type="button" onclick={() => (creating = false)} disabled={submitting}>取消</button>
        <button class="momo-btn momo-btn--primary" type="submit" disabled={submitting}>
          {submitting ? '创建中…' : '创建并开始编辑'}
        </button>
      </div>
    </form>
  {/if}

  {#if filtered.length === 0}
    <div class="empty-state">
      {#if albums.length === 0}
        <p>还没有页面。</p>
        <p>点右上角「新建页面」，给这次旅行或这一天起个名字。</p>
      {:else}
        <p>没有匹配「{query}」的页面。</p>
      {/if}
    </div>
  {:else}
    <div class="album-grid">
      {#each filtered as album (album.slug)}
        <article class="album-row">
          <button class="album-open" type="button" onclick={() => onOpen(album.slug)}>
            <div class="album-cover" style={album.coverHash ? '' : 'background:linear-gradient(140deg,#eee7db,#d9e2e4)'}>
              {#if album.coverHash}
                <img src={imageUrl(album.coverHash, 'thumb')} alt="" loading="lazy" decoding="async" />
              {/if}
            </div>
            <div class="album-info">
              <div class="album-title-row">
                <span class="album-title">{album.title}</span>
                {#if album.draft}<span class="badge badge--draft">草稿</span>{/if}
                {#if album.pinTop > 0}<span class="badge badge--pin">置顶</span>{/if}
              </div>
              <div class="album-meta">
                {#if album.publishedAt}<span>{formatDate(album.publishedAt)}</span>{/if}
                <span>{album.refCount} 张</span>
                <span class="album-slug">{album.slug}</span>
              </div>
              {#if album.description}<p class="album-desc">{album.description}</p>{/if}
            </div>
          </button>
          <button class="album-delete" type="button" title="删除页面" aria-label={`删除 ${album.title}`} onclick={() => onDelete(album.slug)}>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6h18" /><path d="M8 6V4h8v2" /><path d="M19 6l-1 14H6L5 6" /><path d="M10 11v5" /><path d="M14 11v5" /></svg>
          </button>
        </article>
      {/each}
    </div>
  {/if}
</div>
