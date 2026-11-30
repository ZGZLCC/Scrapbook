/** Svelte actions：入场动画与瀑布流。 */

export interface RevealOptions {
  delay?: number;
  /** pop = 轻微放大上浮；rise = 只上浮，适合正文底部导航 */
  kind?: 'pop' | 'rise';
}

export function reveal(node: HTMLElement, options: RevealOptions = {}) {
  if (!node.hasAttribute('data-reveal')) {
    node.setAttribute('data-reveal', options.kind ?? 'pop');
  }
  if (options.delay) node.style.setProperty('--reveal-delay', `${options.delay}ms`);

  if (!('IntersectionObserver' in window)) {
    node.classList.add('is-revealed');
    return { destroy() {} };
  }

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        node.classList.add('is-revealed');
        observer.disconnect();
      }
    },
    { rootMargin: '0px 0px -40px 0px' },
  );
  observer.observe(node);

  return {
    update(next: RevealOptions) {
      if (next.delay) node.style.setProperty('--reveal-delay', `${next.delay}ms`);
    },
    destroy() {
      observer.disconnect();
    },
  };
}

/** 瀑布流：卡片保持自然高度，按 1px 行高写跨度，后面的卡片回填空隙。 */
export function masonry(node: HTMLElement) {
  let frame = 0;
  let cardObserver: ResizeObserver | null = null;
  let wallObserver: ResizeObserver | null = null;
  let mutationObserver: MutationObserver | null = null;

  const apply = () => {
    frame = 0;
    const gap = parseFloat(getComputedStyle(node).columnGap) || 20;
    node.classList.add('is-masonry');
    const cards = Array.from(node.children).filter(
      (child): child is HTMLElement => child instanceof HTMLElement,
    );
    for (const card of cards) {
      const span = Math.max(1, Math.ceil((card.offsetHeight + gap) / 1));
      const value = `span ${span}`;
      if (card.style.gridRowEnd !== value) card.style.gridRowEnd = value;
    }
  };

  const schedule = () => {
    if (frame) return;
    frame = requestAnimationFrame(apply);
  };

  const observeCards = () => {
    cardObserver?.disconnect();
    if (!('ResizeObserver' in window)) return;
    cardObserver = new ResizeObserver(schedule);
    for (const child of Array.from(node.children)) {
      if (child instanceof HTMLElement) cardObserver.observe(child);
    }
  };

  apply();
  document.fonts?.ready.then(schedule).catch(() => {});
  observeCards();

  if ('ResizeObserver' in window) {
    wallObserver = new ResizeObserver(() => {
      observeCards();
      schedule();
    });
    wallObserver.observe(node);
  } else {
    (window as Window).addEventListener('resize', schedule, { passive: true });
  }

  if ('MutationObserver' in window) {
    mutationObserver = new MutationObserver(() => {
      observeCards();
      schedule();
    });
    mutationObserver.observe(node, { childList: true });
  }

  return {
    destroy() {
      if (frame) cancelAnimationFrame(frame);
      cardObserver?.disconnect();
      wallObserver?.disconnect();
      mutationObserver?.disconnect();
      window.removeEventListener('resize', schedule);
    },
  };
}
