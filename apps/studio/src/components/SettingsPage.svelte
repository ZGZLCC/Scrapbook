<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import type { FontFamily, HomePhoto, ImageSize, MusicTrack, Settings } from '@scrapbook/shared';
  import { formatBytes } from '@scrapbook/shared';
  import { FONT_ROLES, FONT_ROLE_LABELS } from '@scrapbook/ui';
  import { api } from '../lib/tauri';

  let {
    settings,
    homePhotos,
    fonts,
    music,
    canRestoreDefaults = false,
    imageUrl,
    onSaved,
    onDirtyChange,
    onError,
    onToast,
    onFontsChanged,
    onEnsureDefaults,
    onMusicChanged,
  }: {
    settings: Settings;
    homePhotos: HomePhoto[];
    fonts: FontFamily[];
    music: MusicTrack[];
    canRestoreDefaults?: boolean;
    imageUrl: (hash: string, size: ImageSize) => string;
    onSaved: (message?: string) => Promise<void>;
    onDirtyChange: (dirty: boolean) => void;
    onError: (cause: unknown) => void;
    onToast: (message: string, duration?: number) => void;
    onFontsChanged: () => Promise<void>;
    onEnsureDefaults: () => Promise<Settings | null>;
    onMusicChanged: () => Promise<void>;
  } = $props();

  let draft = $state<Settings>(JSON.parse(JSON.stringify(settings)) as Settings);
  let original = $state(JSON.stringify(draft));
  let dirty = $derived(JSON.stringify(draft) !== original);
  let saving = $state(false);
  let importing = $state(false);
  let addingMusic = $state(false);
  let musicLabel = $state('');

  $effect(() => {
    onDirtyChange(dirty);
  });

  export async function save() {
    if (!dirty || saving) return;
    saving = true;
    try {
      await api.saveSettings($state.snapshot(draft) as Settings);
      original = JSON.stringify($state.snapshot(draft));
      await onSaved('设置已保存');
    } catch (cause) {
      onError(cause);
    } finally {
      saving = false;
    }
  }

  function setFixedHash(value: string) {
    draft.hero.fixedHash = value || null;
  }

  function setHeroMode(value: string) {
    draft.hero.mode = value;
    if (value === 'fixed') {
      const exists = homePhotos.some(
        (photo) => photo.blobHash === draft.hero.fixedHash,
      );
      if (!exists) draft.hero.fixedHash = homePhotos[0]?.blobHash ?? null;
    }
  }

  onMount(() => {
    if (draft.hero.mode !== 'fixed') return;
    const exists = homePhotos.some((photo) => photo.blobHash === draft.hero.fixedHash);
    if (!exists && homePhotos[0]) draft.hero.fixedHash = homePhotos[0].blobHash;
  });

  function setFont(role: (typeof FONT_ROLES)[number], value: string) {
    draft.fonts[role] = value ? Number(value) : null;
  }

  function fontBytes(font: FontFamily): number {
    return font.faces.reduce((sum, face) => sum + (face.size || 0), 0);
  }

  async function importFonts() {
    if (importing) return;
    const selected = await openDialog({
      multiple: true,
      directory: false,
      filters: [{ name: '字体', extensions: ['ttf', 'otf', 'woff', 'woff2'] }],
    });
    const paths = selected == null ? [] : Array.isArray(selected) ? selected : [selected];
    if (paths.length === 0) return;

    importing = true;
    let imported = 0;
    try {
      for (const path of paths) {
        await api.importFont(path);
        imported += 1;
      }
      await onFontsChanged();
      onToast(`已导入 ${imported} 个字体`);
    } catch (cause) {
      onError(cause);
    } finally {
      importing = false;
    }
  }

  async function deleteFont(font: FontFamily) {
    if (
      !window.confirm(
        `从数据库里删除字体「${font.label}」？删除后需要在设置里重新选择字体，保存后生效。`,
      )
    ) {
      return;
    }
    try {
      await api.deleteFont(font.id);
      for (const role of FONT_ROLES) {
        if (draft.fonts[role] === font.id) draft.fonts[role] = null;
      }
      await onFontsChanged();
      onToast('字体已删除，记得保存设置');
    } catch (cause) {
      onError(cause);
    }
  }

  async function ensureDefaults() {
    const next = await onEnsureDefaults();
    if (!next) return;
    draft.fonts = JSON.parse(JSON.stringify(next.fonts));
    const baseline = JSON.parse(original);
    baseline.fonts = next.fonts;
    original = JSON.stringify(baseline);
  }

  function formatDuration(seconds: number | null): string {
    if (!seconds || !Number.isFinite(seconds)) return '时长未知';
    const total = Math.round(seconds);
    return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
  }

  function setFixedMusic(value: string) {
    draft.music.fixedId = value ? Number(value) : null;
  }

  async function addMusic() {
    if (addingMusic) return;
    const picked = await openDialog({
      multiple: true,
      directory: false,
      filters: [{ name: '音频', extensions: ['mp3', 'm4a', 'aac', 'wav', 'flac', 'ogg', 'opus'] }],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;

    addingMusic = true;
    let added = 0;
    const errors: string[] = [];
    try {
      for (let index = 0; index < paths.length; index++) {
        musicLabel = `处理中 ${index + 1}/${paths.length}`;
        const result = await api.addMusic([paths[index]]);
        added += result.added.length;
        errors.push(...result.errors);
        if (!draft.music.fixedId && result.added[0]) draft.music.fixedId = result.added[0].id;
      }
      if (errors.length) onError(errors.join('\n'));
      await onMusicChanged();
      if (added) onToast(`已添加 ${added} 首背景音乐，记得保存设置`);
    } catch (cause) {
      onError(cause);
    } finally {
      addingMusic = false;
      musicLabel = '';
    }
  }

  async function removeMusic(track: MusicTrack) {
    if (!window.confirm(`从数据库里删除「${track.filename}」？`)) return;
    try {
      await api.deleteMusic(track.id);
      if (draft.music.fixedId === track.id) draft.music.fixedId = null;
      await onMusicChanged();
      onToast('音乐已删除，记得保存设置');
    } catch (cause) {
      onError(cause);
    }
  }
</script>

<div class="settings-page">
  <header class="section-head">
    <div>
      <h2>站点设置</h2>
      <p>这些设置存在数据库里，跟着这个数据库一起分享。</p>
    </div>
  </header>

  <section class="settings-section">
    <h3>身份</h3>
    <div class="settings-grid">
      <label class="field">
        <span class="momo-label">应用名 / 页头标题</span>
        <input class="momo-field" bind:value={draft.title} />
      </label>
      <label class="field">
        <span class="momo-label">副标题</span>
        <input class="momo-field" bind:value={draft.subtitle} />
      </label>
      <label class="field field--wide">
        <span class="momo-label">一句话简介</span>
        <input class="momo-field" bind:value={draft.description} />
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>开屏</h3>
    <div class="settings-grid">
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.hero.enable} />
        <span>启用整屏开屏</span>
      </label>
      <label class="field">
        <span class="momo-label">播放方式</span>
        <select
          class="momo-field"
          value={draft.hero.mode}
          onchange={(event) => setHeroMode(event.currentTarget.value)}
        >
          <option value="carousel">顺序轮播</option>
          <option value="random">随机轮播</option>
          <option value="fixed">固定一张</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">轮播间隔（秒）</span>
        <input class="momo-field" type="number" min="3" max="120" step="1" bind:value={draft.hero.intervalSecs} />
      </label>
      <label class="field">
        <span class="momo-label">切换动画</span>
        <select class="momo-field" bind:value={draft.hero.transition}>
          <option value="fade">淡入淡出</option>
          <option value="slide">向左滑动</option>
          <option value="none">直接切换</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">动画时长（秒）</span>
        <input
          class="momo-field"
          type="number"
          min="0.1"
          max="3"
          step="0.1"
          bind:value={draft.hero.fadeSecs}
          disabled={draft.hero.transition === 'none'}
        />
      </label>
      <label class="field">
        <span class="momo-label">固定照片</span>
        <select
          class="momo-field"
          value={draft.hero.fixedHash ?? ''}
          disabled={draft.hero.mode !== 'fixed'}
          onchange={(event) => setFixedHash(event.currentTarget.value)}
        >
          {#if homePhotos.length === 0}
            <option value="">没有首页照片</option>
          {/if}
          {#each homePhotos as photo (photo.id)}
            <option value={photo.blobHash}>{photo.filename}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        <span class="momo-label">标题</span>
        <input class="momo-field" bind:value={draft.hero.title} placeholder="留空时用应用名" />
      </label>
      <label class="field">
        <span class="momo-label">副标题</span>
        <input class="momo-field" bind:value={draft.hero.subtitle} placeholder="留空时用站点副标题" />
      </label>
      <label class="field field--wide">
        <span class="momo-label">黑色蒙版浓度：{draft.hero.mask.toFixed(2)}</span>
        <input class="range" type="range" min="0" max="0.9" step="0.01" bind:value={draft.hero.mask} />
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>页面墙</h3>
    <div class="settings-grid settings-grid--4">
      <label class="field">
        <span class="momo-label">列数</span>
        <input class="momo-field" type="number" min="1" max="6" bind:value={draft.wall.columns} />
      </label>
      <label class="field">
        <span class="momo-label">间距 px</span>
        <input class="momo-field" type="number" min="0" max="80" bind:value={draft.wall.gap} />
      </label>
      <label class="field">
        <span class="momo-label">圆角 px</span>
        <input class="momo-field" type="number" min="0" max="40" bind:value={draft.wall.radius} />
      </label>
      <label class="field">
        <span class="momo-label">每页数量</span>
        <input class="momo-field" type="number" min="1" max="100" bind:value={draft.wall.perPage} />
      </label>
      <label class="field">
        <span class="momo-label">排序</span>
        <select class="momo-field" bind:value={draft.wall.sort}>
          <option value="newest">新 → 旧</option>
          <option value="oldest">旧 → 新</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">分页样式</span>
        <select class="momo-field" bind:value={draft.wall.pager}>
          <option value="numbers">页码</option>
          <option value="prevnext">上一页 / 下一页</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">页面墙封面</span>
        <select class="momo-field" bind:value={draft.wall.coverFit}>
          <option value="natural">完整图片（不裁剪）</option>
          <option value="crop">自动裁剪（统一比例）</option>
        </select>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.wall.showDate} />
        <span>显示日期</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.wall.showCount} />
        <span>显示张数</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.wall.showDescription} />
        <span>显示描述</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.wall.keyboardPaging} />
        <span>键盘 ← → 翻页</span>
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>页面</h3>
    <div class="settings-grid settings-grid--4">
      <label class="field">
        <span class="momo-label">照片间距 px</span>
        <input class="momo-field" type="number" min="0" max="40" bind:value={draft.album.gap} />
      </label>
      <label class="field">
        <span class="momo-label">照片圆角 px</span>
        <input class="momo-field" type="number" min="0" max="40" bind:value={draft.album.radius} />
      </label>
      <label class="field">
        <span class="momo-label">悬停效果</span>
        <select class="momo-field" bind:value={draft.album.hover}>
          <option value="zoom">轻微放大</option>
          <option value="index">显示序号</option>
          <option value="none">无</option>
        </select>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.album.showCount} />
        <span>显示「共 N 张」</span>
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>图片查看器</h3>
    <div class="settings-grid settings-grid--4">
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.viewer.counter} />
        <span>显示计数</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.viewer.loop} />
        <span>循环翻页</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.viewer.caption} />
        <span>显示图注</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.viewer.doubleTapZoom} />
        <span>双击缩放</span>
      </label>
      <label class="field">
        <span class="momo-label">切图动画</span>
        <select class="momo-field" bind:value={draft.viewer.animation}>
          <option value="fly">飞入飞出</option>
          <option value="fade">淡入淡出</option>
          <option value="none">无</option>
        </select>
      </label>
      <label class="field field--wide">
        <span class="momo-label">背景暗度：{draft.viewer.backdrop.toFixed(2)}</span>
        <input class="range" type="range" min="0.2" max="1" step="0.01" bind:value={draft.viewer.backdrop} />
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>观感</h3>
    <div class="settings-grid">
      <label class="field">
        <span class="momo-label">阅读器主题</span>
        <select class="momo-field" bind:value={draft.theme.mode}>
          <option value="system">跟随系统</option>
          <option value="light">亮色</option>
          <option value="dark">暗色</option>
        </select>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.theme.lqip} />
        <span>图片弥散占位（LQIP）</span>
      </label>
      <label class="check-field">
        <input type="checkbox" bind:checked={draft.theme.aos} />
        <span>卡片入场动画</span>
      </label>
    </div>
  </section>

  <section class="settings-section">
    <h3>背景音乐</h3>
    <p class="font-hint">
      音乐文件存进当前数据库，跟着数据库一起分享；阅读器安装包本身不带音乐。
      不添加音乐时，阅读器顶栏不会显示音乐按钮；播放时一直循环，直到在阅读器里暂停。
    </p>

    <div class="settings-grid">
      <label class="field">
        <span class="momo-label">播放方式</span>
        <select
          class="momo-field"
          value={draft.music.mode}
          onchange={(event) => (draft.music.mode = event.currentTarget.value)}
        >
          <option value="sequential">顺序播放</option>
          <option value="random">随机播放（默认）</option>
          <option value="fixed">固定播放一首</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">固定播放的曲目</span>
        <select
          class="momo-field"
          value={draft.music.fixedId ?? ''}
          disabled={draft.music.mode !== 'fixed' || music.length === 0}
          onchange={(event) => setFixedMusic(event.currentTarget.value)}
        >
          {#if music.length === 0}
            <option value="">没有音乐</option>
          {/if}
          {#each music as track (track.id)}
            <option value={track.id}>{track.filename}</option>
          {/each}
        </select>
      </label>
    </div>

    <div class="font-library">
      <div class="font-library-head">
        <span class="momo-label">数据库里的音乐 · {music.length}</span>
        <div class="font-library-actions">
          <button class="momo-btn momo-btn--sm" type="button" onclick={addMusic} disabled={addingMusic}>
            {addingMusic ? musicLabel : '添加音乐…'}
          </button>
        </div>
      </div>

      {#if music.length === 0}
        <p class="font-empty">还没有背景音乐；不添加时阅读器不显示音乐按钮。</p>
      {:else}
        <ul class="font-list">
          {#each music as track (track.id)}
            <li class="font-item">
              <div class="font-item-main">
                <span class="font-item-name">{track.filename}</span>
                <span class="font-item-meta">
                  {formatDuration(track.duration)} · {formatBytes(track.size)}
                </span>
              </div>
              <button class="font-remove" type="button" onclick={() => removeMusic(track)}>
                删除
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>

  <section class="settings-section">
    <h3>字体</h3>
    <p class="font-hint">
      字体文件存在当前数据库里，跟着数据库一起分享；阅读器安装包不带字体。选「系统默认」就不嵌入字体。
      导入字体前请自行确认该字体允许随数据库分发。
    </p>

    <div class="settings-grid">
      {#each FONT_ROLES as role (role)}
        <label class="field">
          <span class="momo-label">{FONT_ROLE_LABELS[role]}</span>
          <select
            class="momo-field"
            value={draft.fonts[role] ?? ''}
            onchange={(event) => setFont(role, event.currentTarget.value)}
          >
            <option value="">系统默认</option>
            {#each fonts as font (font.id)}
              <option value={font.id}>{font.label}</option>
            {/each}
          </select>
        </label>
      {/each}
    </div>

    <div class="font-library">
      <div class="font-library-head">
        <span class="momo-label">数据库里的字体 · {fonts.length}</span>
        <div class="font-library-actions">
          <button
            class="momo-btn momo-btn--sm"
            type="button"
            onclick={importFonts}
            disabled={importing}
          >
            {importing ? '导入中…' : '导入字体…'}
          </button>
          {#if canRestoreDefaults}
            <button
              class="momo-btn momo-btn--sm momo-btn--primary"
              type="button"
              onclick={ensureDefaults}
            >
              补全默认字体
            </button>
          {/if}
        </div>
      </div>

      {#if fonts.length === 0}
        <p class="font-empty">这个数据库还没有字体；阅读器会用系统默认字体。</p>
      {:else}
        <ul class="font-list">
          {#each fonts as font (font.id)}
            <li class="font-item">
              <div class="font-item-main">
                <span class="font-item-name">{font.label}</span>
                <span class="font-item-meta">
                  {font.source === 'builtin' ? '内置' : '导入'} · {font.faces.length} 个文件 · {formatBytes(
                    fontBytes(font),
                  )}
                </span>
              </div>
              <button class="font-remove" type="button" onclick={() => deleteFont(font)}>
                删除
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>

  <p class="settings-note">
    设置保存在当前数据库里；改完保存后，用 Viewer 打开这个数据库就能看到效果。轮播图在「首页照片」里管理。
  </p>
</div>

<style>
  .font-hint {
    margin: 0 0 var(--momo-space-4);
    max-width: 46em;
    font-family: var(--momo-font-sans);
    font-size: var(--momo-font-size-sm);
    line-height: var(--momo-leading-relaxed);
    color: var(--text-color-70);
  }

  .font-library {
    margin-top: var(--momo-space-4);
    padding: var(--momo-space-4);
    border: 1px solid var(--border-color);
    border-radius: var(--momo-radius-lg);
    background: #fbfbf8;
  }

  .font-library-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--momo-space-3);
  }

  .font-library-head .momo-label {
    margin: 0;
  }

  .font-library-actions {
    display: flex;
    align-items: center;
    gap: var(--momo-space-2);
  }

  .font-list {
    margin: var(--momo-space-3) 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .font-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--momo-space-3);
    padding: 8px 10px;
    border: 1px solid var(--border-color);
    border-radius: var(--momo-radius-md);
    background: var(--surface-color);
  }

  .font-item-main {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .font-item-name {
    font-family: var(--momo-font-sans);
    font-size: var(--momo-font-size-sm);
    font-weight: var(--momo-font-weight-semibold);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .font-item-meta {
    font-family: var(--momo-font-sans);
    font-size: var(--momo-font-size-2xs);
    color: var(--text-color-30);
  }

  .font-remove {
    flex: none;
    padding: 2px 8px;
    border: 1px solid #f0c7c2;
    border-radius: var(--momo-radius-sm);
    background: #fff7f6;
    color: #b42318;
    font-family: var(--momo-font-sans);
    font-size: var(--momo-font-size-xs);
  }

  .font-empty {
    margin: var(--momo-space-3) 0 0;
    font-family: var(--momo-font-sans);
    font-size: var(--momo-font-size-sm);
    color: var(--text-color-30);
  }
</style>
