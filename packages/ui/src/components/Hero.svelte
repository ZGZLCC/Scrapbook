<script lang="ts">
  import { onMount } from 'svelte';
  import type { HomePhoto, ImageSize, Settings } from '@scrapbook/shared';

  let {
    photos,
    settings,
    imageUrl,
    onExplore,
  }: {
    photos: HomePhoto[];
    settings: Settings;
    imageUrl: (hash: string, size: ImageSize) => string;
    onExplore?: () => void;
  } = $props();

  const pool = $derived.by(() => {
    if (!photos.length) return [];
    if (settings.hero.mode === 'fixed') {
      const fixed = settings.hero.fixedHash
        ? photos.find((photo) => photo.blobHash === settings.hero.fixedHash)
        : undefined;
      return [fixed ?? photos[0]];
    }
    return photos;
  });

  let heroEl = $state<HTMLElement>();
  let active = $state(0);
  let back = $state(-1);
  let frontVisible = $state(false);
  let destroyed = false;

  const current = $derived(pool[active]);
  const title = $derived(settings.hero.title || settings.title);
  const subtitle = $derived(settings.hero.subtitle || settings.subtitle);
  const randomMode = $derived(settings.hero.mode === 'random');
  const fadeSecs = $derived(
    settings.hero.transition === 'none'
      ? 0
      : Math.min(3, Math.max(0.1, Number(settings.hero.fadeSecs) || 1.2)),
  );

  function nextIndex(): number {
    if (pool.length <= 1) return 0;
    if (randomMode) {
      let next = active;
      while (next === active) {
        next = Math.floor(Math.random() * pool.length);
      }
      return next;
    }
    return (active + 1) % pool.length;
  }

  function srcAt(index: number): string {
    const photo = pool[index];
    return photo ? imageUrl(photo.blobHash, 'full') : '';
  }

  function preload(url: string): Promise<void> {
    if (!url) return Promise.resolve();
    return new Promise((resolve) => {
      const image = new Image();
      let settled = false;
      const done = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      image.onload = done;
      image.onerror = done;
      image.src = url;
      image
        .decode?.()
        .then(done)
        .catch(done);
      window.setTimeout(done, 4000);
    });
  }

  function advance() {
    if (destroyed || pool.length <= 1) return;
    if (document.hidden) return;
    const heroHeight = heroEl?.offsetHeight ?? window.innerHeight;
    if (window.scrollY > heroHeight * 0.75) return;

    const next = nextIndex();
    const url = srcAt(next);
    void preload(url).then(() => {
      if (destroyed) return;
      back = active;
      active = next;
      frontVisible = false;
      requestAnimationFrame(() => {
        if (!destroyed) frontVisible = true;
      });
    });
  }

  function explore() {
    if (onExplore) {
      onExplore();
      return;
    }
    document.getElementById('home-wall')?.scrollIntoView({
      behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
    });
  }

  onMount(() => {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    const root = document.documentElement;
    let frame = 0;

    const update = () => {
      frame = 0;
      const height = Math.max(heroEl?.offsetHeight ?? window.innerHeight, 1);
      const raw = Math.min(1, Math.max(0, window.scrollY / height));
      root.style.setProperty('--photo-pos', raw.toFixed(4));
      const eased = reduced.matches && raw > 0 ? 1 : raw * raw * (3 - 2 * raw);
      root.style.setProperty('--photo-p', eased.toFixed(4));
    };

    const onScroll = () => {
      if (frame) return;
      frame = requestAnimationFrame(update);
    };

    const onResize = () => {
      update();
    };

    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onResize);
    document.fonts?.ready.then(update).catch(() => {});

    // 首图加载完再淡入，避免黑底上突然出现
    void preload(srcAt(0)).then(() => {
      if (!destroyed) frontVisible = true;
    });

    const seconds = Math.max(3, Number(settings.hero.intervalSecs) || 8);
    const timer =
      reduced.matches || settings.hero.mode === 'fixed' || pool.length <= 1
        ? null
        : window.setInterval(advance, seconds * 1000);

    return () => {
      destroyed = true;
      if (frame) cancelAnimationFrame(frame);
      if (timer) window.clearInterval(timer);
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onResize);
      root.style.removeProperty('--photo-p');
      root.style.removeProperty('--photo-pos');
    };
  });
</script>

<div
  class="hero-layer"
  style={`--hero-mask:${settings.hero.mask};--hero-fade:${fadeSecs}s;background-color:${current?.color ?? '#1b1b1d'}`}
  aria-hidden="true"
>
  {#if back >= 0 && pool[back]}
    <img
      class="hero-photo is-back"
      src={srcAt(back)}
      alt=""
      draggable="false"
      decoding="async"
    />
  {/if}
  {#if current}
    <img
      class="hero-photo is-front"
      class:is-visible={frontVisible}
      src={srcAt(active)}
      alt=""
      draggable="false"
      decoding="async"
      style={`background-color:${current.color}`}
      onload={() => {
        if (!frontVisible) frontVisible = true;
      }}
      onerror={() => {
        if (!frontVisible) frontVisible = true;
      }}
    />
  {/if}
  <div class="hero-shade"></div>
</div>

<section class="hero" bind:this={heroEl} style={`--hero-fade:${fadeSecs}s`}>
  <div class="hero-copy">
    <h1>{title}</h1>
    {#if subtitle}<p>{subtitle}</p>{/if}
  </div>
  <button class="hero-arrow" type="button" onclick={explore} aria-label="向下浏览">
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="m5 9 7 7 7-7" />
    </svg>
  </button>
</section>
