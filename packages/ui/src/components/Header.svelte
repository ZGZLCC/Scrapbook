<script lang="ts">
  import { onMount } from 'svelte';

  let {
    title,
    subtitle = '',
    onHome,
    children,
  }: {
    title: string;
    subtitle?: string;
    onHome?: () => void;
    children?: any;
  } = $props();

  let docked = $state(false);

  onMount(() => {
    const onScroll = () => {
      docked = window.scrollY > 12;
    };
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  });
</script>

<header class="site-header" class:is-docked={docked}>
  <div class="site-header-inner">
    {#if onHome}
      <button class="site-title" type="button" onclick={onHome} aria-label="回到首页">
        {title}
        {#if subtitle}<span class="site-title-sub">{subtitle}</span>{/if}
      </button>
    {:else}
      <span class="site-title">
        {title}
        {#if subtitle}<span class="site-title-sub">{subtitle}</span>{/if}
      </span>
    {/if}

    <div class="site-actions">
      {#if children}{@render children()}{/if}
    </div>
  </div>
</header>
