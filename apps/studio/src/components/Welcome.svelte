<script lang="ts">
  import type { RecentDatabase } from '@scrapbook/shared';

  let {
    recent,
    busy = false,
    onCreate,
    onOpen,
    onOpenRecent,
  }: {
    recent: RecentDatabase[];
    busy?: boolean;
    onCreate: () => void;
    onOpen: () => void;
    onOpenRecent: (path: string) => void;
  } = $props();

  function fileName(path: string): string {
    return path.split(/[\\/]/).pop() || path;
  }
</script>

<main class="welcome">
  <div class="welcome-card">
    <div class="welcome-mark" aria-hidden="true">
      <span></span><span></span><span></span>
    </div>
    <h1>Scrapbook <em>Studio</em></h1>
    <p class="welcome-sub">做一本可以送出去的 Scrapbook。</p>

    <div class="welcome-actions">
      <button class="momo-btn momo-btn--primary momo-btn--lg" type="button" onclick={onCreate} disabled={busy}>
        新建数据库
      </button>
      <button class="momo-btn momo-btn--lg" type="button" onclick={onOpen} disabled={busy}>
        打开数据库
      </button>
    </div>

    <p class="welcome-hint">
      一个 <code>.scrapbook</code> 文件就是一个完整作品；做好后发给别人，用 Scrapbook 打开就能看。
    </p>

    {#if recent.length > 0}
      <div class="welcome-recent">
        <div class="welcome-label">最近编辑</div>
        {#each recent as item (item.path)}
          <button class="welcome-recent-item" type="button" onclick={() => onOpenRecent(item.path)}>
            <span class="welcome-recent-title">{item.title || fileName(item.path)}</span>
            <span class="welcome-recent-path">{item.path}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</main>
