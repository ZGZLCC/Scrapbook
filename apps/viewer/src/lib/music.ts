/** 背景音乐的播放顺序。和 Svelte 无关，方便单独测试。 */

export type MusicMode = 'sequential' | 'random' | 'fixed' | string;

/**
 * 下一首的索引。
 * - 顺序：按列表循环；
 * - 随机：换一首（只有一首时还是这一首）；
 * - 固定：一直放固定曲目，找不到时用第一首。
 * first=true 表示刚开始播放（随机模式下第一首也随机）。
 */
export function nextTrackIndex(
  count: number,
  mode: MusicMode,
  fixedIndex: number,
  current: number,
  first: boolean,
  random: () => number = Math.random,
): number {
  if (count <= 0) return -1;
  if (mode === 'fixed') return fixedIndex >= 0 ? fixedIndex : 0;
  if (mode === 'random' && count > 1) {
    if (first || current < 0) return Math.floor(random() * count);
    const offset = Math.floor(random() * (count - 1));
    return (current + 1 + offset) % count;
  }
  return first ? 0 : (current + 1) % count;
}
