<script lang="ts">
  let {
    current,
    total,
    pager = 'numbers',
    onPage,
  }: {
    current: number;
    total: number;
    pager?: string;
    onPage: (page: number) => void;
  } = $props();

  function pageWindow(currentPage: number, totalPages: number): (number | 'gap')[] {
    const span = 1;
    const pages = new Set<number>([1, totalPages, currentPage]);
    for (let offset = 1; offset <= span; offset++) {
      if (currentPage - offset >= 1) pages.add(currentPage - offset);
      if (currentPage + offset <= totalPages) pages.add(currentPage + offset);
    }
    const sorted = [...pages].filter((page) => page >= 1 && page <= totalPages).sort((a, b) => a - b);
    const result: (number | 'gap')[] = [];
    let previous = 0;
    for (const page of sorted) {
      if (previous && page - previous > 1) result.push('gap');
      result.push(page);
      previous = page;
    }
    return result;
  }

  const pages = $derived(pageWindow(current, total));
  const prevnext = $derived(pager === 'prevnext');
</script>

{#if total > 1}
  <nav class="pager" aria-label="相册分页">
    <button
      class="pager-btn"
      type="button"
      aria-disabled={current <= 1 ? 'true' : undefined}
      aria-label="上一页"
      title="上一页 (←)"
      onclick={() => current > 1 && onPage(current - 1)}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="15 18 9 12 15 6" /></svg>
    </button>

    {#if !prevnext}
      {#each pages as page}
        {#if page === 'gap'}
          <span class="pager-gap" aria-hidden="true">…</span>
        {:else}
          <button
            class="pager-btn"
            type="button"
            aria-current={page === current ? 'page' : undefined}
            aria-label={`第 ${page} 页`}
            onclick={() => onPage(page)}
          >
            {page}
          </button>
        {/if}
      {/each}
    {:else}
      <span class="pager-gap">{current} / {total}</span>
    {/if}

    <button
      class="pager-btn"
      type="button"
      aria-disabled={current >= total ? 'true' : undefined}
      aria-label="下一页"
      title="下一页 (→)"
      onclick={() => current < total && onPage(current + 1)}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 18 15 12 9 6" /></svg>
    </button>
  </nav>
{/if}
