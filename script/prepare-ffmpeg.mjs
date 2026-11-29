// 准备 Studio 内置的 ffmpeg（仅 Windows 安装包使用）。
// 优先从系统 PATH 复制；没有就下载 Gyan 的 essentials build。
// macOS 暂不打包，Studio 回退到系统 ffmpeg（brew install ffmpeg）。

import { execFileSync } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readdirSync, statSync, copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const resources = path.join(root, 'apps', 'studio', 'src-tauri', 'resources');
const destination = path.join(resources, 'ffmpeg.exe');

if (process.platform !== 'win32') {
  console.log('[ffmpeg] 非 Windows，跳过内置 ffmpeg（使用系统 ffmpeg）。');
  process.exit(0);
}

if (existsSync(destination)) {
  console.log(`[ffmpeg] 已存在：${destination}`);
  process.exit(0);
}

mkdirSync(resources, { recursive: true });

function findOnPath() {
  try {
    const output = execFileSync('where.exe', ['ffmpeg'], { encoding: 'utf8' });
    const first = output.split(/\r?\n/).map((line) => line.trim()).find(Boolean);
    return first && existsSync(first) ? first : null;
  } catch {
    return null;
  }
}

function findFile(directory, name) {
  for (const entry of readdirSync(directory)) {
    const full = path.join(directory, entry);
    const info = statSync(full);
    if (info.isDirectory()) {
      const found = findFile(full, name);
      if (found) return found;
    } else if (entry.toLowerCase() === name) {
      return full;
    }
  }
  return null;
}

async function download(url, file) {
  console.log(`[ffmpeg] 下载 ${url}`);
  const response = await fetch(url);
  if (!response.ok || !response.body) throw new Error(`下载失败：HTTP ${response.status}`);
  await new Promise((resolve, reject) => {
    const output = createWriteStream(file);
    const reader = response.body.getReader();
    const pump = async () => {
      try {
        for (;;) {
          const { done, value } = await reader.read();
          if (done) break;
          output.write(Buffer.from(value));
        }
        output.end(resolve);
      } catch (error) {
        reject(error);
      }
    };
    void pump();
  });
}

let source = findOnPath();
if (source) {
  // Chocolatey 的 ffmpeg.exe 是 shim，不是真正的二进制；不要把它打进安装包。
  if (statSync(source).size < 1_000_000) source = null;
}
if (!source) {
  const zip = path.join(tmpdir(), `scrapbook-ffmpeg-${Date.now()}.zip`);
  const extract = path.join(tmpdir(), `scrapbook-ffmpeg-${Date.now()}`);
  mkdirSync(extract, { recursive: true });
  const urls = [
    'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip',
    'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip',
  ];
  let downloaded = false;
  for (const url of urls) {
    try {
      await download(url, zip);
      downloaded = true;
      break;
    } catch (error) {
      console.warn(`[ffmpeg] 下载失败：${error.message}`);
    }
  }
  if (!downloaded) throw new Error('无法下载 ffmpeg，请手动放到 apps/studio/src-tauri/resources/');
  execFileSync('powershell.exe', [
    '-NoProfile',
    '-Command',
    `Expand-Archive -LiteralPath '${zip.replace(/'/g, "''")}' -DestinationPath '${extract.replace(/'/g, "''")}' -Force`,
  ]);
  source = findFile(extract, 'ffmpeg.exe');
}

if (!source) throw new Error('找不到 ffmpeg.exe，请安装 ffmpeg 或手动放到 apps/studio/src-tauri/resources/');
copyFileSync(source, destination);
console.log(`[ffmpeg] 已复制到 ${destination}`);
