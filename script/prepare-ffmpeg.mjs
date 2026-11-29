// 准备 Studio 内置的 ffmpeg。
// Windows：复制 PATH 里的 ffmpeg.exe，或下载 BtbN/Gyan 构建。
// macOS：只做 Apple Silicon（arm64），下载 ffmpeg-static 的 darwin-arm64。

import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  createWriteStream,
  existsSync,
  mkdirSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const resources = path.join(root, 'apps', 'studio', 'src-tauri', 'resources');

if (process.platform === 'darwin') {
  const destination = path.join(resources, 'ffmpeg');
  if (existsSync(destination)) {
    console.log(`[ffmpeg] 已存在：${destination}`);
    process.exit(0);
  }
  mkdirSync(resources, { recursive: true });
  const release = 'b6.1.1';
  const base = `https://github.com/eugeneware/ffmpeg-static/releases/download/${release}`;
  const cache = path.join(tmpdir(), `scrapbook-ffmpeg-mac-${process.pid}-${Date.now()}`);
  mkdirSync(cache, { recursive: true });

  const grab = async (arch) => {
    const url = `${base}/ffmpeg-darwin-${arch}.gz`;
    console.log(`[ffmpeg] 下载 ${arch}`);
    const response = await fetch(url);
    if (!response.ok) throw new Error(`下载失败：HTTP ${response.status} ${url}`);
    const compressed = Buffer.from(await response.arrayBuffer());
    const binary = gunzipSync(compressed);
    const output = path.join(cache, `ffmpeg-${arch}`);
    writeFileSync(output, binary);
    chmodSync(output, 0o755);
    return output;
  };

  const arm64 = await grab('arm64');
  copyFileSync(arm64, destination);
  chmodSync(destination, 0o755);
  try {
    execFileSync('codesign', ['--force', '--sign', '-', destination]);
    console.log('[ffmpeg] 已 ad-hoc 签名');
  } catch (error) {
    console.warn(`[ffmpeg] codesign 跳过：${error.message}`);
  }
  console.log(execFileSync('file', [destination], { encoding: 'utf8' }).trim());
  rmSync(cache, { recursive: true, force: true });
  console.log(`[ffmpeg] 已生成 arm64 二进制：${destination}`);
  process.exit(0);
}

if (process.platform !== 'win32') {
  console.log('[ffmpeg] 非 Windows / macOS，跳过内置 ffmpeg（使用系统 ffmpeg）。');
  process.exit(0);
}

const destination = path.join(resources, 'ffmpeg.exe');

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
