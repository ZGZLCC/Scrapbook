// 从 tauri CLI 的二进制里取出内嵌的 NSIS 模板（include_str! 的原样字节）。
// 只在第一次生成 assets/installer/installer.nsi 时用；生成后模板跟着仓库走。
import { readFileSync, writeFileSync } from 'node:fs';

const binary = readFileSync(
  'node_modules/.pnpm/@tauri-apps+cli-win32-x64-msvc@2.12.6/node_modules/@tauri-apps/cli-win32-x64-msvc/cli.win32-x64-msvc.node',
);

const startMarker = Buffer.from('Unicode true\r\nManifestDPIAware true\r\n');
const start = binary.indexOf(startMarker);
if (start < 0) throw new Error('template start not found');

const tailMarker = Buffer.from('Function CreateOrUpdateDesktopShortcut');
const tail = binary.lastIndexOf(tailMarker);
if (tail < 0) throw new Error('template tail not found');

const endMarker = Buffer.from('\r\nFunctionEnd\r\n');
const end = binary.indexOf(endMarker, tail);
if (end < 0) throw new Error('template end not found');

const template = binary.subarray(start, end + endMarker.length).toString('utf8');
for (const placeholder of ['{{product_name}}', '{{main_binary_path}}', '{{#each resources}}']) {
  if (!template.includes(placeholder)) throw new Error(`missing ${placeholder}`);
}
writeFileSync('assets/installer/installer.nsi', template);
console.log(`extracted ${template.length} chars, ${template.split('\n').length} lines`);
