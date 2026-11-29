<script lang="ts">
  import { tick } from 'svelte';
  import type { ViewerSettings } from '@scrapbook/shared';

  export interface LightboxItem {
    full: string;
    thumb?: string;
    caption?: string;
    alt?: string;
  }

  let { settings }: { settings: ViewerSettings } = $props();

  let items = $state<LightboxItem[]>([]);
  let index = $state(0);
  let visible = $state(false);
  let ready = $state(false);
  let scale = $state(1);
  let x = $state(0);
  let y = $state(0);
  let stageEl = $state<HTMLElement>();
  let imgEl = $state<HTMLImageElement>();
  let closeBtn = $state<HTMLButtonElement>();
  let lastFocus: HTMLElement | null = null;

  let pointerId: number | null = null;
  let startX = 0;
  let startY = 0;
  let baseX = 0;
  let baseY = 0;
  let moved = false;

  const current = $derived(items[index]);
  const atStart = $derived(!settings.loop && index <= 0);
  const atEnd = $derived(!settings.loop && index >= items.length - 1);

  const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

  export function open(nextItems: LightboxItem[], position: number) {
    if (!nextItems.length) return;
    items = nextItems;
    index = clamp(position, 0, nextItems.length - 1);
    scale = 1;
    x = 0;
    y = 0;
    ready = false;
    visible = true;
    lastFocus = document.activeElement as HTMLElement | null;
    document.body.classList.add('is-locked');
    void tick().then(() => closeBtn?.focus({ preventScroll: true }));
  }

  export function close() {
    if (!visible) return;
    visible = false;
    document.body.classList.remove('is-locked');
    lastFocus?.focus?.({ preventScroll: true });
    lastFocus = null;
  }

  function go(delta: number) {
    if (!items.length) return;
    let next = index + delta;
    if (next < 0) {
      if (!settings.loop) return;
      next = items.length - 1;
    }
    if (next >= items.length) {
      if (!settings.loop) return;
      next = 0;
    }
    index = next;
    scale = 1;
    x = 0;
    y = 0;
    ready = false;
  }

  function resetView() {
    scale = 1;
    x = 0;
    y = 0;
  }

  function clampPan() {
    const stage = stageEl;
    const image = imgEl;
    if (!stage || !image) return;
    const maxX = Math.max(0, (image.clientWidth * scale - stage.clientWidth) / 2);
    const maxY = Math.max(0, (image.clientHeight * scale - stage.clientHeight) / 2);
    x = clamp(x, -maxX, maxX);
    y = clamp(y, -maxY, maxY);
  }

  function applyZoom(next: number, originX = 0, originY = 0) {
    const value = clamp(next, 0.5, 8);
    if (Math.abs(value - scale) < 0.0001) return;
    const ratio = value / scale;
    x = originX - (originX - x) * ratio;
    y = originY - (originY - y) * ratio;
    scale = value;
    if (scale <= 1.001) {
      x = 0;
      y = 0;
    } else {
      clampPan();
    }
  }

  function toggleZoom() {
    if (scale > 1.01) resetView();
    else applyZoom(2.5, 0, 0);
  }

  function wheelZoom(node: HTMLElement) {
    const handler = (event: WheelEvent) => {
      if (!visible) return;
      event.preventDefault();
      const rect = node.getBoundingClientRect();
      const originX = event.clientX - rect.left - rect.width / 2;
      const originY = event.clientY - rect.top - rect.height / 2;
      applyZoom(scale * Math.exp(-event.deltaY * 0.0015), originX, originY);
    };
    node.addEventListener('wheel', handler, { passive: false });
    return {
      destroy() {
        node.removeEventListener('wheel', handler);
      },
    };
  }

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    const stage = stageEl;
    if (!stage) return;
    pointerId = event.pointerId;
    startX = event.clientX;
    startY = event.clientY;
    baseX = x;
    baseY = y;
    moved = false;
    stage.setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent) {
    if (pointerId !== event.pointerId) return;
    const dx = event.clientX - startX;
    const dy = event.clientY - startY;
    if (Math.abs(dx) > 4 || Math.abs(dy) > 4) moved = true;
    if (scale > 1.001) {
      x = baseX + dx;
      y = baseY + dy;
      clampPan();
    }
  }

  function onPointerUp(event: PointerEvent) {
    if (pointerId !== event.pointerId) return;
    const dx = event.clientX - startX;
    const dy = event.clientY - startY;
    if (scale <= 1.001 && moved && Math.abs(dx) > 60 && Math.abs(dx) > Math.abs(dy) * 1.2) {
      go(dx < 0 ? 1 : -1);
    }
    const stage = stageEl;
    if (stage?.hasPointerCapture(event.pointerId)) stage.releasePointerCapture(event.pointerId);
    pointerId = null;
  }

  function onStageClick(event: MouseEvent) {
    if (event.target !== stageEl || moved) return;
    close();
  }

  $effect(() => {
    if (!visible) return;
    const onKey = (event: KeyboardEvent) => {
      if (!visible) return;
      switch (event.key) {
        case 'Escape':
          close();
          break;
        case 'ArrowLeft':
          go(-1);
          break;
        case 'ArrowRight':
          go(1);
          break;
        case '+':
        case '=':
          applyZoom(scale * 1.6);
          break;
        case '-':
        case '_':
          applyZoom(scale / 1.6);
          break;
        case '0':
          resetView();
          break;
        default:
          return;
      }
      event.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  $effect(() => {
    if (!visible || !current) return;
    for (const offset of [1, -1]) {
      const item = items[(index + offset + items.length) % items.length];
      if (!item?.full) continue;
      const image = new Image();
      image.src = item.full;
    }
  });

  $effect(() => {
    return () => {
      document.body.classList.remove('is-locked');
    };
  });
</script>

{#if visible && current}
  <div
    class="lightbox"
    style={`--lb-backdrop:${settings.backdrop}`}
    data-animation={settings.animation}
    role="dialog"
    aria-modal="true"
    aria-label="图片查看器"
  >
    <button class="lightbox-backdrop" type="button" aria-label="关闭查看器" onclick={close}></button>

    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
    <div
      class="lightbox-stage"
      class:is-zoomed={scale > 1.001}
      role="application"
      aria-label="图片舞台"
      bind:this={stageEl}
      use:wheelZoom
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onclick={onStageClick}
    >
      {#if !ready}
        <div class="lightbox-loading" aria-label="加载中"></div>
      {/if}
      {#key index}
        <img
          class="lightbox-img"
          class:is-ready={ready}
          bind:this={imgEl}
          src={current.full}
          alt={current.alt ?? ''}
          draggable="false"
          style={`transform: translate3d(${x}px, ${y}px, 0) scale(${scale})`}
          onload={() => (ready = true)}
          onerror={() => (ready = true)}
          ondblclick={settings.doubleTapZoom ? toggleZoom : undefined}
        />
      {/key}
    </div>

    <button
      class="lightbox-nav lightbox-prev"
      type="button"
      aria-label="上一张"
      title="上一张 (←)"
      disabled={atStart || items.length <= 1}
      onclick={() => go(-1)}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="15 18 9 12 15 6" /></svg>
    </button>
    <button
      class="lightbox-nav lightbox-next"
      type="button"
      aria-label="下一张"
      title="下一张 (→)"
      disabled={atEnd || items.length <= 1}
      onclick={() => go(1)}
    >
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 18 15 12 9 6" /></svg>
    </button>

    <div class="lightbox-bar">
      {#if settings.counter}
        <span class="lightbox-counter">{index + 1} / {items.length}</span>
      {/if}
      <span class="lightbox-spacer"></span>
      <button class="lightbox-btn" type="button" aria-label="缩小" title="缩小 (-)" disabled={scale <= 0.5} onclick={() => applyZoom(scale / 1.6)}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><line x1="20" y1="20" x2="16.2" y2="16.2" /><line x1="8" y1="11" x2="14" y2="11" /></svg>
      </button>
      <span class="lightbox-zoom">{Math.round(scale * 100)}%</span>
      <button class="lightbox-btn" type="button" aria-label="放大" title="放大 (+)" disabled={scale >= 8} onclick={() => applyZoom(scale * 1.6)}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><line x1="20" y1="20" x2="16.2" y2="16.2" /><line x1="8" y1="11" x2="14" y2="11" /><line x1="11" y1="8" x2="11" y2="14" /></svg>
      </button>
      <button class="lightbox-btn" type="button" aria-label="恢复默认比例" title="恢复默认比例 (0)" disabled={scale <= 1.001 && x === 0 && y === 0} onclick={resetView}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 9V5a2 2 0 0 1 2-2h4" /><path d="M21 9V5a2 2 0 0 0-2-2h-4" /><path d="M3 15v4a2 2 0 0 0 2 2h4" /><path d="M21 15v4a2 2 0 0 1-2 2h-4" /></svg>
      </button>
      <button class="lightbox-btn lightbox-close" bind:this={closeBtn} type="button" aria-label="关闭" title="关闭 (Esc)" onclick={close}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg>
      </button>
    </div>

    {#if settings.caption && (current.caption || current.alt)}
      <p class="lightbox-caption">{current.caption || current.alt}</p>
    {/if}
  </div>
{/if}
