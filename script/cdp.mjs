#!/usr/bin/env node
/** 开发辅助：通过 WebView2 的 CDP 端口读页面 / 截图。
 *  启动 App 时设置 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
 *  node script/cdp.mjs eval "document.body.innerText"
 *  node script/cdp.mjs shot out.png
 */
import WebSocket from 'ws';
import fs from 'node:fs';

const host = process.env.CDP_HOST || '127.0.0.1:9222';
const targets = await (await fetch(`http://${host}/json`)).json();
const target =
  targets.find((item) => item.type === 'page' && !item.url.startsWith('devtools://')) ??
  targets[0];
if (!target) throw new Error('没有找到可调试页面');

const socket = new WebSocket(target.webSocketDebuggerUrl);
let nextId = 1;
const pending = new Map();
socket.on('message', (raw) => {
  let message;
  try {
    message = JSON.parse(String(raw));
  } catch {
    return;
  }
  if (message.id && pending.has(message.id)) {
    pending.get(message.id)(message);
    pending.delete(message.id);
  }
});
await new Promise((resolve, reject) => {
  socket.once('open', resolve);
  socket.once('error', reject);
});

function send(method, params = {}) {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    pending.set(id, (message) => {
      if (message.error) reject(new Error(JSON.stringify(message.error)));
      else resolve(message.result);
    });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

const command = process.argv[2] || 'eval';
if (command === 'eval') {
  const expression = process.argv[3] || 'document.body.innerText';
  const result = await send('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  console.log(JSON.stringify(result.result?.value ?? result.result, null, 2));
} else if (command === 'shot') {
  await send('Page.enable').catch(() => {});
  const out = process.argv[3] || 'shot.png';
  const result = await send('Page.captureScreenshot', {
    format: 'png',
    captureBeyondViewport: false,
  });
  fs.writeFileSync(out, Buffer.from(result.data, 'base64'));
  console.log(out);
} else if (command === 'url') {
  console.log(target.url);
} else {
  console.error(`未知命令：${command}`);
  process.exitCode = 1;
}

socket.close();
