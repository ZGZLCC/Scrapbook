/**
 * 翻页转场。
 *
 * 沿用 Momo 的节奏：旧页面很快退场，新页面淡入并带一点位移，曲线是
 * cubic-bezier(0.22, 1, 0.36, 1)。优先用浏览器原生的 View Transitions
 * （Windows 的 WebView2 / 新版 macOS WebKit 都支持），旧系统退回纯 CSS 入场。
 */

export type PageDirection = 'forward' | 'back';

interface TransitionLike {
  finished: Promise<void>;
  skipTransition?: () => void;
}

type TransitionDocument = Document & {
  startViewTransition?: (callback: () => void | Promise<void>) => TransitionLike;
};

let current: TransitionLike | null = null;
let sequence = 0;

/** 快照会拍下当前 DOM，先把视口里的入场元素点亮，避免新页面被拍成空白。 */
function settleVisibleReveals() {
  for (const node of document.querySelectorAll<HTMLElement>('[data-reveal]:not(.is-revealed)')) {
    const rect = node.getBoundingClientRect();
    if (rect.bottom > 0 && rect.top < window.innerHeight) node.classList.add('is-revealed');
  }
}

function prefersReducedMotion(): boolean {
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export async function pageTransition(
  direction: PageDirection,
  update: () => void | Promise<void>,
): Promise<void> {
  const root = document.documentElement;
  const start = (document as TransitionDocument).startViewTransition;
  const token = String(++sequence);

  if (typeof start !== 'function' || prefersReducedMotion()) {
    root.dataset.pageDir = direction;
    root.dataset.pageToken = token;
    try {
      await update();
    } finally {
      window.setTimeout(() => {
        if (root.dataset.pageToken === token) {
          delete root.dataset.pageDir;
          delete root.dataset.pageToken;
        }
      }, 520);
    }
    return;
  }

  current?.skipTransition?.();
  root.dataset.pageDir = direction;
  root.dataset.pageToken = token;

  const transition = start.call(document, async () => {
    await update();
    settleVisibleReveals();
  });
  current = transition;

  try {
    await transition.finished;
  } catch {
    // 连续翻页时上一段转场会被 skip，属于正常情况。
  } finally {
    if (current === transition) current = null;
    if (root.dataset.pageToken === token) {
      delete root.dataset.pageDir;
      delete root.dataset.pageToken;
    }
  }
}
