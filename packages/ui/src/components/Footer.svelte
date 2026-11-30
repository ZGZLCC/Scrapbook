<script lang="ts">
  let {
    title,
    albumCount = 0,
    photoCount = 0,
  }: { title: string; albumCount?: number; photoCount?: number } = $props();
</script>

<footer class="site-footer">
  <span>{title}</span>
  <span>
    {#if albumCount > 0}{albumCount} 个页面{/if}
    {#if photoCount > 0}{#if albumCount > 0} · {/if}{photoCount} 张照片{/if}
    {#if albumCount === 0 && photoCount === 0}用照片和文字留下一点东西{/if}
  </span>
</footer>
