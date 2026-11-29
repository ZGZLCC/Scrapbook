<script lang="ts">
  import type { HomePhoto, ImageSize, Settings } from '@scrapbook/shared';
  import { api } from '../lib/tauri';

  let {
    settings,
    homePhotos,
    imageUrl,
    onSaved,
    onDirtyChange,
    onError,
  }: {
    settings: Settings;
    homePhotos: HomePhoto[];
    imageUrl: (hash: string, size: ImageSize) => string;
    onSaved: (message?: string) => Promise<void>;
    onDirtyChange: (dirty: boolean) => void;
    onError: (cause: unknown) => void;
  } = $props();

  let draft = $state<Settings>(JSON.parse(JSON.stringify(settings)) as Settings);
  let original = $state(JSON.stringify(draft));
  let dirty = $derived(JSON.stringify(draft) !== original);
  let saving = $state(false);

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
</script>

<div class="settings-page">
  <header class="section-head">
    <div>
      <h2>站点设置</h2>
      <p>这些设置存在数据库里，跟着这本相册一起分享。</p>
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
        <select class="momo-field" bind:value={draft.hero.mode}>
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
          <option value="none">直接切换</option>
        </select>
      </label>
      <label class="field">
        <span class="momo-label">淡入淡出时长（秒）</span>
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
          onchange={(event) => setFixedHash(event.currentTarget.value)}
        >
          <option value="">第一张</option>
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
    <h3>相册墙</h3>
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
    <h3>相册页</h3>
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

  <p class="settings-note">
    设置保存在当前数据库里；改完保存后，用 Viewer 打开这个数据库就能看到效果。轮播图在「首页照片」里管理。
  </p>
</div>
