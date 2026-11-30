<script lang="ts">
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import type {
    AlbumDetail,
    AlbumDraft,
    ImageSize,
    Settings,
  } from '@scrapbook/shared';
  import { extractImageRefs, formatDate } from '@scrapbook/shared';
  import { Lightbox, renderBody } from '@scrapbook/ui';
  import { api } from '../lib/tauri';

  let {
    detail,
    settings,
    imageUrl,
    previewStyle = '',
    onRefresh,
    onSaved,
    onDirtyChange,
    onError,
  }: {
    detail: AlbumDetail;
    settings: Settings;
    imageUrl: (hash: string, size: ImageSize) => string;
    previewStyle?: string;
    onRefresh: () => Promise<void>;
    onSaved: (message?: string) => Promise<void>;
    onDirtyChange: (dirty: boolean) => void;
    onError: (cause: unknown) => void;
  } = $props();

  function toDraft(source: AlbumDetail): AlbumDraft {
    return {
      slug: source.album.slug,
      title: source.album.title,
      publishedAt: source.album.publishedAt.slice(0, 10),
      description: source.album.description,
      body: source.body,
      draft: source.album.draft,
      pinTop: source.album.pinTop,
      coverName: source.album.coverName,
      legacySlug: source.album.legacySlug || source.album.slug,
      extraJson: source.album.extraJson || '{}',
    };
  }

  let draft = $state<AlbumDraft>(toDraft(detail));
  let original = $state(JSON.stringify(draft));
  let dirty = $derived(JSON.stringify(draft) !== original);
  let saving = $state(false);
  let uploading = $state(false);
  let selected = $state<string[]>([]);

  let bodyEl = $state<HTMLTextAreaElement>();
  let previewEl = $state<HTMLElement>();
  let lightbox = $state<any>();
  let uploadLabel = $state('');
  let keepOriginal = $state(localStorage.getItem('scrapbook:keep-original') === '1');

  const usedRefs = $derived(new Set(extractImageRefs(draft.body)));
  const refCount = $derived(usedRefs.size);
  const selectedPhotos = $derived(
    detail.photos.filter((photo) => selected.includes(photo.filename)),
  );

  const previewHtml = $derived.by(() => {
    const byFilename = new Map(detail.photos.map((photo) => [photo.filename, photo]));
    return renderBody(draft.body, {
      title: draft.title,
      imageUrl,
      lqip: settings.theme.lqip,
      resolvePhoto: (filename) => {
        const photo = byFilename.get(filename);
        if (!photo) return undefined;
        return {
          filename: photo.filename,
          hash: photo.blobHash,
          width: photo.width,
          height: photo.height,
          color: photo.color,
          kind: photo.kind,
          mime: photo.mime,
          duration: photo.duration,
        };
      },
    });
  });

  $effect(() => {
    onDirtyChange(dirty);
  });

  export async function save() {
    if (saving || !dirty) return;
    saving = true;
    try {
      await api.updateAlbum($state.snapshot(draft) as AlbumDraft);
      original = JSON.stringify($state.snapshot(draft));
      await onSaved('已保存');
    } catch (cause) {
      onError(cause);
    } finally {
      saving = false;
    }
  }

  function focusSelection(start: number, end = start) {
    requestAnimationFrame(() => {
      if (!bodyEl) return;
      bodyEl.focus();
      bodyEl.setSelectionRange(start, end);
    });
  }

  function insertRaw(text: string) {
    const element = bodyEl;
    const start = element?.selectionStart ?? draft.body.length;
    const end = element?.selectionEnd ?? start;
    draft.body = `${draft.body.slice(0, start)}${text}${draft.body.slice(end)}`;
    focusSelection(start + text.length);
  }

  function wrap(before: string, after: string, placeholder: string) {
    const element = bodyEl;
    const start = element?.selectionStart ?? draft.body.length;
    const end = element?.selectionEnd ?? start;
    const selectedText = draft.body.slice(start, end) || placeholder;
    draft.body = `${draft.body.slice(0, start)}${before}${selectedText}${after}${draft.body.slice(end)}`;
    focusSelection(start + before.length, start + before.length + selectedText.length);
  }

  function insertCollage(filenames: string[], columns = 3) {
    if (!filenames.length) return;
    const count = Math.max(1, Math.min(4, columns));
    const lines = filenames.map((filename) => `![${filename}](./${filename})`).join('\n\n');
    insertRaw(`\n:::collage{columns=${count}}\n${lines}\n:::\n\n`);
  }

  function toggleSelect(filename: string) {
    selected = selected.includes(filename)
      ? selected.filter((value) => value !== filename)
      : [...selected, filename];
  }

  async function uploadPhotos() {
    if (uploading) return;
    const picked = await openDialog({
      multiple: true,
      directory: false,
      filters: [
        {
          name: '照片 / 视频 / 音频',
          extensions: [
            'jpg',
            'jpeg',
            'png',
            'webp',
            'heic',
            'heif',
            'avif',
            'mp4',
            'm4v',
            'mov',
            'webm',
            'mkv',
            'avi',
            'mp3',
            'm4a',
            'aac',
            'wav',
            'flac',
            'ogg',
            'opus',
          ],
        },
      ],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;
    uploading = true;
    uploadLabel = '准备中…';
    try {
      const added: Array<{ filename: string }> = [];
      const errors: string[] = [];
      for (let index = 0; index < paths.length; index++) {
        uploadLabel = `处理中 ${index + 1}/${paths.length}`;
        const result = await api.addPhotos(detail.album.slug, [paths[index]], keepOriginal);
        added.push(...result.added);
        errors.push(...result.errors);
      }
      if (errors.length) onError(errors.join('\n'));
      if (added.length) {
        await onRefresh();
        insertCollage(
          added.map((photo) => photo.filename),
          Math.min(3, added.length),
        );
      }
    } catch (cause) {
      onError(cause);
    } finally {
      uploading = false;
      uploadLabel = '';
    }
  }

  async function setCover(filename: string) {
    try {
      await api.setCover(detail.album.slug, filename);
      draft.coverName = filename;
      await onRefresh();
    } catch (cause) {
      onError(cause);
    }
  }

  async function removePhoto(filename: string) {
    if (!window.confirm(`删除照片「${filename}」？正文里的引用会变成缺图。`)) return;
    try {
      await api.deletePhoto(detail.album.slug, filename);
      selected = selected.filter((value) => value !== filename);
      await onRefresh();
    } catch (cause) {
      onError(cause);
    }
  }

  function onPreviewClick(event: MouseEvent) {
    const target = (event.target as HTMLElement).closest('[data-full]') as HTMLElement | null;
    if (!target || !previewEl?.contains(target)) return;
    event.preventDefault();
    const nodes = Array.from(previewEl.querySelectorAll<HTMLElement>('[data-full]'));
    const items = nodes.map((node) => {
      const image = node.querySelector('img');
      return {
        full: node.dataset.full || image?.getAttribute('src') || '',
        thumb: image?.getAttribute('src') || '',
        caption: node.dataset.caption || '',
        alt: image?.getAttribute('alt') || '',
      };
    });
    lightbox?.open(items, nodes.indexOf(target));
  }
</script>

<div class="editor">
  <div class="editor-main">
    <section class="meta-panel">
      <div class="meta-grid">
        <label class="field field--wide">
          <span class="momo-label">标题</span>
          <input class="momo-field" bind:value={draft.title} placeholder="页面标题" />
        </label>
        <label class="field">
          <span class="momo-label">路径（文件夹名，创建后不可改）</span>
          <input class="momo-field" value={draft.slug} readonly />
        </label>
        <label class="field">
          <span class="momo-label">日期</span>
          <input class="momo-field" type="date" bind:value={draft.publishedAt} />
        </label>
        <label class="field field--wide">
          <span class="momo-label">描述（页面卡片上的一句话）</span>
          <input class="momo-field" bind:value={draft.description} placeholder="可以留空" />
        </label>
        <label class="field">
          <span class="momo-label">封面</span>
          <select class="momo-field" bind:value={draft.coverName}>
            <option value="">自动（第一张引用的照片）</option>
            {#each detail.photos as photo (photo.id)}
              <option value={photo.filename}>{photo.filename}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span class="momo-label">置顶权重</span>
          <input class="momo-field" type="number" min="0" step="1" bind:value={draft.pinTop} />
        </label>
        <label class="check-field">
          <input type="checkbox" bind:checked={draft.draft} />
          <span>草稿（成品里不显示）</span>
        </label>
      </div>
    </section>

    <section class="body-panel">
      <div class="panel-head">
        <span class="panel-title">正文</span>
        <span class="panel-hint">Momo 语法：空行分段、# 标题、:::collage 照片组</span>
      </div>

      <div class="toolbar">
        <button class="tool-btn" type="button" title="二级标题" onclick={() => insertRaw('\n## ')}>H2</button>
        <button class="tool-btn" type="button" title="粗体" onclick={() => wrap('**', '**', '粗体')}><strong>B</strong></button>
        <button class="tool-btn" type="button" title="引用" onclick={() => insertRaw('\n> ')}>❝</button>
        <button class="tool-btn" type="button" title="折叠（悬停显示）" onclick={() => wrap('!!', '!!', '折叠内容')}>折叠</button>
        <button class="tool-btn" type="button" title="彩虹文字" onclick={() => wrap('==', '==', '彩虹文字')}>彩虹</button>
        <button class="tool-btn" type="button" title="下划线" onclick={() => wrap('++', '++', '下划线')}>下划线</button>
        <button class="tool-btn" type="button" title="居中引用" onclick={() => insertRaw('\n::quote[写一句想强调的话]\n')}>引用块</button>
        <span class="toolbar-sep"></span>
        <button
          class="tool-btn"
          type="button"
          disabled={selectedPhotos.length === 0}
          title="插入所选照片"
          onclick={() => selectedPhotos.length === 1 && insertRaw(`\n![${selectedPhotos[0].filename}](./${selectedPhotos[0].filename})\n`)}
        >
          插入照片
        </button>
        {#each [2, 3, 4] as columns}
          <button
            class="tool-btn"
            type="button"
            disabled={selectedPhotos.length < 2}
            title={`${columns} 列照片组`}
            onclick={() => insertCollage(selectedPhotos.map((photo) => photo.filename), columns)}
          >
            {columns} 列
          </button>
        {/each}
      </div>

      <textarea
        class="body-input"
        bind:this={bodyEl}
        bind:value={draft.body}
        spellcheck="false"
        placeholder={'# 第一天\n\n写点什么。\n\n:::collage{columns=3}\n![照片](./IMG_0001.webp)\n:::'}
      ></textarea>
    </section>

    <section class="photos-panel">
      <div class="panel-head">
        <span class="panel-title">照片库 <span class="panel-count">{detail.photos.length}</span></span>
        <div class="panel-actions">
          {#if selected.length > 0}
            <span class="selected-count">已选 {selected.length}</span>
            <button class="momo-btn momo-btn--sm momo-btn--ghost" type="button" onclick={() => (selected = [])}>清空选择</button>
          {/if}
          <label class="import-keep" title="把导入的原始文件也存进数据库，导出时可选择是否带上">
            <input
              type="checkbox"
              bind:checked={keepOriginal}
              onchange={() => localStorage.setItem('scrapbook:keep-original', keepOriginal ? '1' : '0')}
            />
            保留原文件
          </label>
          <button class="momo-btn momo-btn--sm momo-btn--primary" type="button" onclick={uploadPhotos} disabled={uploading}>
            {uploading ? uploadLabel : '添加照片 / 视频 / 音频'}
          </button>
        </div>
      </div>

      {#if detail.photos.length === 0}
        <div class="photos-empty">
          <p>这个页面还没有照片。</p>
          <button class="momo-btn" type="button" onclick={uploadPhotos} disabled={uploading}>选择照片…</button>
        </div>
      {:else}
        <div class="photo-grid">
          {#each detail.photos as photo (photo.id)}
            <div class="photo-tile" class:is-selected={selected.includes(photo.filename)}>
              <button class="photo-thumb" type="button" onclick={() => toggleSelect(photo.filename)} title={photo.filename}>
                <img src={imageUrl(photo.blobHash, 'thumb')} alt={photo.filename} loading="lazy" decoding="async" />
                {#if photo.kind !== 'image'}<span class="media-mark">{photo.kind === 'video' ? '视频' : '音频'}</span>{/if}
                {#if usedRefs.has(photo.filename)}<span class="used-mark" title="正文已引用">✓</span>{/if}
                {#if photo.filename === draft.coverName}<span class="cover-mark">封面</span>{/if}
              </button>
              <div class="photo-name" title={photo.filename}>{photo.filename}</div>
              <div class="photo-actions">
                <button type="button" onclick={() => setCover(photo.filename)}>设为封面</button>
                <button type="button" class="photo-remove" onclick={() => removePhoto(photo.filename)}>删除</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>

  <aside class="editor-preview">
    <div class="preview-head">
      <span>实时预览</span>
      <span class="preview-meta">{refCount} 张 · {draft.draft ? '草稿' : '发布'}</span>
    </div>
    <div class="preview-scroll">
      <div class="preview-paper" style={previewStyle}>
        <header class="preview-title">
          <h2>{draft.title || '未命名页面'}</h2>
          <div class="preview-sub">
            {#if draft.publishedAt}<span>{formatDate(draft.publishedAt)}</span>{/if}
            {#if refCount > 0}<span>共 {refCount} 张</span>{/if}
          </div>
          {#if draft.description}<p>{draft.description}</p>{/if}
        </header>
        <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
        <div
          class="album-body preview-body"
          bind:this={previewEl}
          onclick={onPreviewClick}
          data-hover={settings.album.hover}
          style={`--album-radius:${settings.album.radius};--collage-gap:${settings.album.gap}`}
        >
          {@html previewHtml}
        </div>
      </div>
    </div>
  </aside>
</div>

<Lightbox bind:this={lightbox} settings={settings.viewer} />
