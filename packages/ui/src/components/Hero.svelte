<script lang="ts">
  import { onMount } from 'svelte';
  import type { HomePhoto, ImageSize, Settings } from '@scrapbook/shared';

  let {
    photos,
    settings,
    imageUrl,
    intro = true,
    onExplore,
  }: {
    photos: HomePhoto[];
    settings: Settings;
    imageUrl: (hash: string, size: ImageSize) => string;
    intro?: boolean;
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

  const title = $derived(settings.hero.title || settings.title);
  const subtitle = $derived(settings.hero.subtitle || settings.subtitle);
  const randomMode = $derived(settings.hero.mode === 'random');
  const animation = $derived(
    settings.hero.transition === 'slide'
      ? 'slide'
      : settings.hero.transition === 'none'
        ? 'none'
        : 'fade',
  );
  const fadeSecs = $derived(
    animation === 'none' ? 0 : Math.min(3, Math.max(0.1, Number(settings.hero.fadeSecs) || 1.2)),
  );

  let heroEl = $state<HTMLElement>();
  let slotA = $state<HTMLImageElement>();
  let slotB = $state<HTMLImageElement>();
  let activeSlot = 0;
  let activeIndex = 0;
  let swapBusy = false;
  let destroyed = false;
  let timer: number | null = null;
  let bgColor = $state('#1b1b1d');

  function srcAt(index: number): string {
    const photo = pool[index];
    return photo ? imageUrl(photo.blobHash, 'full') : '';
  }

  function nextIndex(): number {
    if (pool.length <= 1) return 0;
    if (randomMode) {
      let next = activeIndex;
      while (next === activeIndex) {
        next = Math.floor(Math.random() * pool.length);
      }
      return next;
    }
    return (activeIndex + 1) % pool.length;
  }

  function waitImage(image: HTMLImageElement): Promise<void> {
    return new Promise((resolve) => {
      let settled = false;
      const done = () => {
        if (settled) return;
        settled = true;
        resolve();
      };
      if (image.complete && image.naturalWidth > 0) {
        image.decode?.().then(done).catch(done);
        done();
        return;
      }
      image.addEventListener('load', done, { once: true });
      image.addEventListener('error', done, { once: true });
      window.setTimeout(done, 4000);
      image.decode?.().then(done).catch(done);
    });
  }

  function resetSlot(image: HTMLImageElement) {
    image.classList.add('no-transition');
    image.dataset.state = 'hidden';
    // 强制一次布局，让 transform 在无过渡的情况下归位
    image.getBoundingClientRect();
    image.classList.remove('no-transition');
  }

  async function show(index: number, instant = false) {
    if (swapBusy || destroyed || !slotA || !slotB) return;
    const photo = pool[index];
    if (!photo) return;

    swapBusy = true;
    const target = activeSlot === 0 ? slotB : slotA;
    const outgoing = activeSlot === 0 ? slotA : slotB;

    target.src = imageUrl(photo.blobHash, 'full');
    target.style.backgroundColor = photo.color;
    await waitImage(target);
    if (destroyed) {
      swapBusy = false;
      return;
    }

    if (instant) {
      target.classList.add('no-transition');
      target.dataset.state = 'shown';
      outgoing.dataset.state = 'hidden';
      target.getBoundingClientRect();
      target.classList.remove('no-transition');
    } else {
      target.dataset.state = 'shown';
      outgoing.dataset.state = 'leaving';
      const duration = fadeSecs * 1000;
      if (duration > 0) {
        window.setTimeout(() => {
          if (!destroyed) resetSlot(outgoing);
        }, duration + 60);
      } else {
        resetSlot(outgoing);
      }
    }

    activeSlot = 1 - activeSlot;
    activeIndex = index;
    bgColor = photo.color;
    swapBusy = false;
  }

  async function init() {
    if (!slotA || !slotB || pool.length === 0) return;
    slotB.dataset.state = 'hidden';

    const initial =
      randomMode && pool.length > 1 ? Math.floor(Math.random() * pool.length) : 0;
    const photo = pool[initial];
    slotA.src = imageUrl(photo.blobHash, 'full');
    slotA.style.backgroundColor = photo.color;
    await waitImage(slotA);
    if (destroyed) return;

    slotA.classList.add('no-transition');
    slotA.dataset.state = 'shown';
    slotA.getBoundingClientRect();
    slotA.classList.remove('no-transition');
    activeSlot = 0;
    activeIndex = initial;
    bgColor = photo.color;
  }

  function advance() {
    if (destroyed || pool.length <= 1 || swapBusy) return;
    if (document.hidden) return;
    const heroHeight = heroEl?.offsetHeight ?? window.innerHeight;
    if (window.scrollY > heroHeight * 0.75) return;
    void show(nextIndex());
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
      if (!intro) return;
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

    void init().then(() => {
      if (destroyed) return;
      const seconds = Math.max(3, Number(settings.hero.intervalSecs) || 8);
      if (
        !reduced.matches &&
        settings.hero.mode !== 'fixed' &&
        pool.length > 1
      ) {
        timer = window.setInterval(advance, seconds * 1000);
      }
    });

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
  class:is-ambient={!intro}
  data-hero-anim={intro ? animation : 'fade'}
  style={`--hero-mask:${settings.hero.mask};--hero-fade:${fadeSecs}s;background-color:${bgColor}`}
  aria-hidden="true"
>
  <img
    bind:this={slotA}
    class="hero-photo"
    data-state="hidden"
    alt=""
    draggable="false"
    decoding="async"
  />
  <img
    bind:this={slotB}
    class="hero-photo"
    data-state="hidden"
    alt=""
    draggable="false"
    decoding="async"
  />
  <div class="hero-shade"></div>
</div>

{#if intro}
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
{/if}
