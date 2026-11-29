/**
 * Momo 正文渲染器。
 *
 * 语法与 Momo 对齐：
 * - 标准 Markdown（标题、段落、粗体、列表、引用、表格、代码）
 * - `:::collage{columns=N}` … `:::` 图片组
 * - `::quote[内容]` 居中引用
 * - `!!折叠!!` / `==彩虹==` / `++下划线++`
 * - 图片 `![alt](./x.webp "图注")` 映射到数据库里的 hash
 *
 * 只输出受控 HTML：MarkdownIt 关闭 raw HTML，自定义规则里的文字与属性都经过转义。
 */

import MarkdownIt from 'markdown-it';

type Token = any;

export interface PhotoLookup {
  filename: string;
  hash: string;
  width: number;
  height: number;
  color: string;
  kind?: string;
  mime?: string;
  duration?: number | null;
}

export type ImageSize = 'thumb' | 'full' | 'preview';

export interface RenderContext {
  /** 相册标题：正文第一个 h1 与它完全相同时跳过，避免页头和正文重复 */
  title?: string;
  imageUrl: (hash: string, size: ImageSize) => string;
  resolvePhoto: (filename: string) => PhotoLookup | undefined;
  /** 用 32px 预览图垫底 */
  lqip?: boolean;
  [key: string]: any;
  [key: number]: any;
  [key: symbol]: any;
}

const md = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: false,
  typographer: false,
});

const esc = (value: string) => md.utils.escapeHtml(value);

function normalizeRef(value: string): string {
  let next = value.trim();
  while (next.startsWith('./')) next = next.slice(2);
  next = next.replace(/^\/+/, '');
  try {
    next = decodeURIComponent(next);
  } catch {
    // 保留原样，交给 resolvePhoto 去报告缺失
  }
  return next;
}

/** markdown-it 的链接解析遇到空格会截断；本地图片/音视频先编码成 <./...>。 */
function encodeLocalRefs(body: string): string {
  return body.replace(
    /!\[([^\]]*)\]\(\s*(<[^>]+>|[^)]+?)\s*\)/g,
    (match, alt: string, raw: string) => {
      let target = raw.trim();
      if (!target || /^(https?:|data:|#|\/)/i.test(target)) return match;
      if (target.startsWith('<') && target.endsWith('>')) target = target.slice(1, -1);
      target = target.replace(/^\.\//, '');
      try {
        target = decodeURIComponent(target);
      } catch {
        // 保留原样
      }
      const encoded = target.split('/').map(encodeURIComponent).join('/');
      return `![${alt}](<./${encoded}>)`;
    },
  );
}

function parseImage(
  raw: string,
): { alt: string; src: string; title: string } | null {
  const match = /^!\[([^\]]*)\]\(\s*(<[^>]+>|[^)\s]+)(?:\s+["']([^"']*)["'])?\s*\)\s*$/.exec(
    raw.trim(),
  );
  if (!match) return null;
  return {
    alt: match[1] ?? '',
    src: match[2].replace(/^<|>$/g, ''),
    title: match[3] ?? '',
  };
}

function imageFigure(
  alt: string,
  src: string,
  title: string,
  ctx: RenderContext,
): string {
  const external = /^https?:\/\//i.test(src);
  const photo = external ? undefined : ctx.resolvePhoto(normalizeRef(src));
  if (!photo && !external) {
    return `<span class="missing-photo">照片缺失：${esc(normalizeRef(src))}</span>`;
  }

  const kind = photo?.kind ?? 'image';
  const thumb = photo ? ctx.imageUrl(photo.hash, 'thumb') : src;
  const full = photo ? ctx.imageUrl(photo.hash, 'full') : src;
  const preview = photo && ctx.lqip
    ? ` style="background-image:url(${esc(ctx.imageUrl(photo.hash, 'preview'))});background-size:cover;background-position:center"`
    : '';
  const caption = title.trim();
  const dataCaption = caption ? ` data-caption="${esc(caption)}"` : '';
  const color = photo ? ` style="background-color:${esc(photo.color)}"` : '';

  if (kind === 'video' || kind === 'audio') {
    const media =
      kind === 'video'
        ? `<video controls preload="metadata" playsinline poster="${esc(thumb)}" src="${esc(full)}"${color}></video>`
        : `<audio controls preload="metadata" src="${esc(full)}"></audio>`;
    return (
      `<figure class="body-media body-${kind}"${dataCaption}>` +
      media +
      (caption ? `<figcaption>${esc(caption)}</figcaption>` : '') +
      `</figure>`
    );
  }

  const width = photo ? ` width="${photo.width}" height="${photo.height}"` : '';

  return (
    `<figure class="body-photo" data-full="${esc(full)}"${dataCaption}${preview}>` +
    `<img src="${esc(thumb)}"${width} alt="${esc(alt)}"${color} loading="lazy" decoding="async" />` +
    (caption ? `<figcaption>${esc(caption)}</figcaption>` : '') +
    `</figure>`
  );
}

// ---------------------------------------------------------------------------
// 行内语法：!! 折叠 / == 彩虹 / ++ 下划线
// ---------------------------------------------------------------------------

function addInlineMarker(marker: string, type: string) {
  (md.inline.ruler as any).before('emphasis', type, (state: any, silent: boolean) => {
    const start = state.pos;
    if (!state.src.startsWith(marker, start)) return false;
    const end = state.src.indexOf(marker, start + marker.length);
    if (end < 0) return false;
    const content = state.src.slice(start + marker.length, end);
    if (!content.trim()) return false;
    if (!silent) {
      const token = state.push(type, '', 0);
      token.content = content;
    }
    state.pos = end + marker.length;
    return true;
  });

  md.renderer.rules[type] = (tokens: Token[], idx: number) => {
    const content = esc(tokens[idx].content);
    if (type === 'sb_fold') return `<span class="fold" tabindex="0">${content}</span>`;
    if (type === 'sb_rainbow') return `<span class="rainbow">${content}</span>`;
    return `<u>${content}</u>`;
  };
}

addInlineMarker('!!', 'sb_fold');
addInlineMarker('==', 'sb_rainbow');
addInlineMarker('++', 'sb_underline');

// ---------------------------------------------------------------------------
// 图片：独立段落渲染成 figure，行内图片保持行内
// ---------------------------------------------------------------------------

function figureFromToken(token: Token, ctx: RenderContext): string {
  const src = String(token.attrGet('src') ?? '');
  const title = String(token.attrGet('title') ?? '');
  return imageFigure(token.content, src, title, ctx);
}

md.renderer.rules.image = (tokens, idx, _options, env) => {
  const token = tokens[idx];
  const src = String(token.attrGet('src') ?? '');
  const external = /^https?:\/\//i.test(src);
  const photo = external ? undefined : ctxEnv(env).resolvePhoto(normalizeRef(src));
  if (!photo && !external) {
    return `<span class="missing-photo">照片缺失：${esc(normalizeRef(src))}</span>`;
  }
  const url = photo ? ctxEnv(env).imageUrl(photo.hash, 'thumb') : src;
  const title = token.attrGet('title');
  return (
    `<img src="${esc(url)}" alt="${esc(token.content)}"` +
    (photo ? ` width="${photo.width}" height="${photo.height}"` : '') +
    (photo ? ` style="background-color:${esc(photo.color)}"` : '') +
    (title ? ` title="${esc(String(title))}"` : '') +
    ` loading="lazy" decoding="async" />`
  );
};

function ctxEnv(env: unknown): RenderContext {
  return env as RenderContext;
}

// 把只含一张图片的段落改成 image_block，避免 <p><figure> 这种非法嵌套
(md.core.ruler as any).push('sb_image_block', (state: any) => {
  const tokens: Token[] = state.tokens;
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].type !== 'paragraph_open') continue;
    const inline = tokens[i + 1];
    const close = tokens[i + 2];
    if (!inline || inline.type !== 'inline' || !close || close.type !== 'paragraph_close') {
      continue;
    }
    const children = inline.children ?? [];
    if (children.length !== 1 || children[0].type !== 'image') continue;
    const image = children[0];
    const block = new state.Token('image_block', '', 0);
    block.attrs = image.attrs ? image.attrs.map((attr: [string, string]) => [...attr]) : null;
    block.content = image.content;
    tokens.splice(i, 3, block);
  }
});

md.renderer.rules.image_block = (tokens, idx, _options, env) => {
  return figureFromToken(tokens[idx], ctxEnv(env));
};

// 链接统一在新窗口打开
const defaultLinkOpen =
  md.renderer.rules.link_open ??
  ((tokens, idx, options, _env, self) => self.renderToken(tokens, idx, options));

md.renderer.rules.link_open = (tokens, idx, options, env, self) => {
  const href = String(tokens[idx].attrGet('href') ?? '');
  if (/^https?:\/\//i.test(href)) {
    tokens[idx].attrSet('target', '_blank');
    tokens[idx].attrSet('rel', 'noreferrer noopener');
  }
  return defaultLinkOpen(tokens, idx, options, env, self);
};

// ---------------------------------------------------------------------------
// 块级：collage / quote
// ---------------------------------------------------------------------------

const COLLAGE_OPEN = /^:::collage(?:\s*\{([^}]*)\})?\s*$/;

function renderCollage(lines: string[], ctx: RenderContext, columns: number): string {
  const items: string[] = [];
  const loose: string[] = [];
  for (const line of lines) {
    if (!line.trim()) continue;
    const image = parseImage(line);
    if (!image) {
      loose.push(line);
      continue;
    }
    const photo = /^https?:\/\//i.test(image.src)
      ? undefined
      : ctx.resolvePhoto(normalizeRef(image.src));
    if (!photo && !/^https?:\/\//i.test(image.src)) {
      loose.push(line);
      continue;
    }
    const kind = photo?.kind ?? 'image';
    const thumb = photo ? ctx.imageUrl(photo.hash, 'thumb') : image.src;
    const full = photo ? ctx.imageUrl(photo.hash, 'full') : image.src;
    const ratio = photo ? photo.width / photo.height : 4 / 3;
    const caption = image.title.trim();
    const preview =
      photo && ctx.lqip
        ? `;background-image:url(${esc(ctx.imageUrl(photo.hash, 'preview'))});background-size:cover;background-position:center`
        : '';
    if (kind === 'video') {
      items.push(
        `<figure class="collage-item collage-item--video" style="--ar:${ratio.toFixed(4)}"` +
          (caption ? ` data-caption="${esc(caption)}"` : '') +
          `><video controls preload="metadata" playsinline poster="${esc(thumb)}" src="${esc(full)}"></video></figure>`,
      );
      continue;
    }
    if (kind === 'audio') {
      items.push(
        `<figure class="collage-item collage-item--audio"` +
          (caption ? ` data-caption="${esc(caption)}"` : '') +
          `><audio controls preload="metadata" src="${esc(full)}"></audio></figure>`,
      );
      continue;
    }
    items.push(
      `<figure class="collage-item" style="--ar:${ratio.toFixed(4)}${preview}" data-full="${esc(full)}"` +
        (caption ? ` data-caption="${esc(caption)}"` : '') +
        `>` +
        `<img src="${esc(thumb)}" alt="${esc(image.alt)}"` +
        (photo ? ` width="${photo.width}" height="${photo.height}"` : '') +
        (photo ? ` style="background-color:${esc(photo.color)}"` : '') +
        ` loading="lazy" decoding="async" />` +
        `</figure>`,
    );
  }

  const resolvedColumns =
    items.length <= 1
      ? 1
      : Math.min(4, Math.max(1, Math.min(columns || items.length, items.length)));
  const looseHtml = loose.length
    ? `<p class="collage-note">${loose.map((line) => md.renderInline(line, ctx)).join('<br />')}</p>`
    : '';

  if (!items.length && !looseHtml) return '';
  return (
    `<div class="collage" style="--cols:${resolvedColumns}" data-count="${items.length}">` +
    items.join('') +
    `</div>` +
    looseHtml
  );
}

function stripDuplicateTitle(body: string, title: string): string {
  const wanted = title.trim();
  if (!wanted) return body;
  const lines = body.replace(/\r\n/g, '\n').split('\n');
  let index = 0;
  while (index < lines.length && !lines[index].trim()) index++;
  if (index >= lines.length) return body;
  const first = lines[index].trim();
  const match = /^#\s+(.+?)\s*#*$/.exec(first);
  if (match && match[1].trim() === wanted) {
    lines.splice(index, 1);
    return lines.join('\n');
  }
  return body;
}

export function renderBody(body: string, ctx: RenderContext): string {
  const source = encodeLocalRefs(
    stripDuplicateTitle(body.replace(/\r\n/g, '\n'), ctx.title ?? ''),
  );
  const lines = source.split('\n');
  const parts: string[] = [];
  let buffer: string[] = [];

  const flush = () => {
    const text = buffer.join('\n');
    if (text.trim()) parts.push(md.render(text, ctx));
    buffer = [];
  };

  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    const trimmed = line.trim();

    if (COLLAGE_OPEN.test(trimmed)) {
      flush();
      const open = COLLAGE_OPEN.exec(trimmed);
      const columns = Number(/(\d+)/.exec(open?.[1] ?? '')?.[1] ?? 0);
      const inner: string[] = [];
      index++;
      while (index < lines.length && lines[index].trim() !== ':::') {
        inner.push(lines[index]);
        index++;
      }
      parts.push(renderCollage(inner, ctx, columns));
      continue;
    }

    const quote = /^::quote\[(.*)\]\s*$/.exec(trimmed);
    if (quote) {
      flush();
      parts.push(`<p class="quote-line">${md.renderInline(quote[1], ctx)}</p>`);
      continue;
    }

    buffer.push(line);
  }

  flush();
  return parts.join('\n');
}
