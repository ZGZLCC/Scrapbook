#!/usr/bin/env node
/**
 * Scrapbook 开发面板。
 *
 *   pnpm panel        （或双击根目录的「启动面板.cmd」）
 *
 * 只是开发工具：启动两个 Tauri 开发窗口、打包安装包、导入测试数据。
 * 终端用户不需要它。
 */
import { spawn, spawnSync } from 'node:child_process';
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createInterface } from 'node:readline';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const LOG_DIR = join(ROOT, '.logs');
const STATE_FILE = join(LOG_DIR, 'servers.json');
const IS_WIN = process.platform === 'win32';
mkdirSync(LOG_DIR, { recursive: true });

const c = {
  dim: (s) => `\x1b[2m${s}\x1b[0m`,
  bold: (s) => `\x1b[1m${s}\x1b[0m`,
  green: (s) => `\x1b[32m${s}\x1b[0m`,
  red: (s) => `\x1b[31m${s}\x1b[0m`,
  yellow: (s) => `\x1b[33m${s}\x1b[0m`,
  cyan: (s) => `\x1b[36m${s}\x1b[0m`,
};

const SERVICES = {
  viewer: {
    label: 'Viewer 开发',
    port: 5173,
    command: 'pnpm app:viewer',
    log: join(LOG_DIR, 'viewer.log'),
  },
  studio: {
    label: 'Studio 开发',
    port: 5174,
    command: 'pnpm app:studio',
    log: join(LOG_DIR, 'studio.log'),
  },
};

function loadState() {
  try {
    return JSON.parse(readFileSync(STATE_FILE, 'utf8'));
  } catch {
    return {};
  }
}
function saveState(state) {
  writeFileSync(STATE_FILE, `${JSON.stringify(state, null, 2)}\n`, 'utf8');
}

function portOpen(port, timeout = 500) {
  return new Promise((resolve) => {
    const socket = connect({ port, host: 'localhost' });
    const done = (value) => {
      socket.destroy();
      resolve(value);
    };
    socket.setTimeout(timeout);
    socket.once('connect', () => done(true));
    socket.once('timeout', () => done(false));
    socket.once('error', () => done(false));
  });
}

function pidOnPort(port) {
  try {
    if (IS_WIN) {
      const result = spawnSync(
        'powershell',
        [
          '-NoProfile',
          '-Command',
          `(Get-NetTCPConnection -LocalPort ${port} -State Listen -ErrorAction SilentlyContinue).OwningProcess`,
        ],
        { encoding: 'utf8', timeout: 8000 },
      );
      const pid = Number(String(result.stdout || '').trim().split(/\s+/)[0]);
      return Number.isFinite(pid) && pid > 0 ? pid : null;
    }
    const result = spawnSync('lsof', ['-ti', String(port)], { encoding: 'utf8', timeout: 8000 });
    const pid = Number(String(result.stdout || '').trim().split(/\s+/)[0]);
    return Number.isFinite(pid) && pid > 0 ? pid : null;
  } catch {
    return null;
  }
}

function killTree(pid) {
  if (!pid) return;
  if (IS_WIN) spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore', timeout: 15000 });
  else spawnSync('kill', ['-TERM', `-${pid}`], { stdio: 'ignore', timeout: 15000 });
}

async function waitForPort(port, timeoutMs = 45000) {
  const started = Date.now();
  let dots = 0;
  while (Date.now() - started < timeoutMs) {
    if (await portOpen(port)) {
      if (dots) process.stdout.write('\n');
      return true;
    }
    const seconds = Math.floor((Date.now() - started) / 1000);
    if (seconds > dots) {
      dots = seconds;
      process.stdout.write(c.dim('.'));
    }
    await new Promise((resolve) => setTimeout(resolve, 400));
  }
  if (dots) process.stdout.write('\n');
  return false;
}

async function start(key) {
  const service = SERVICES[key];
  if (await portOpen(service.port)) {
    console.log(c.yellow(`  ${service.label} 已经在跑：http://localhost:${service.port}`));
    return;
  }
  console.log(c.dim(`  启动 ${service.label}…`));
  const fd = openSync(service.log, 'w');
  const child = spawn(service.command, {
    cwd: ROOT,
    shell: true,
    detached: !IS_WIN,
    stdio: ['ignore', fd, fd],
    windowsHide: true,
  });
  closeSync(fd);
  child.unref();
  const state = loadState();
  state[key] = { pid: child.pid, startedAt: new Date().toISOString() };
  saveState(state);
  const ok = await waitForPort(service.port);
  if (ok) {
    console.log(c.green(`  ✅ ${service.label} 已启动（端口 ${service.port}）`));
    console.log(c.dim(`  日志：${service.log}`));
  } else {
    console.log(c.red(`  ❌ 端口 ${service.port} 还没通，看看日志：${service.log}`));
  }
}

async function stop(key) {
  const service = SERVICES[key];
  const state = loadState();
  const pid = pidOnPort(service.port) ?? state[key]?.pid ?? null;
  if (!pid) {
    console.log(c.dim(`  ${service.label} 本来就没在跑`));
    delete state[key];
    saveState(state);
    return;
  }
  killTree(pid);
  if (state[key]?.pid && state[key].pid !== pid) killTree(state[key].pid);
  delete state[key];
  saveState(state);
  const still = await portOpen(service.port);
  console.log(still ? c.yellow(`  ⚠️ 端口 ${service.port} 还在占用`) : c.green(`  ✅ 已停止 ${service.label}`));
}

async function status() {
  for (const service of Object.values(SERVICES)) {
    const open = await portOpen(service.port);
    console.log(
      `  ${service.label.padEnd(14)} ${open ? c.green('运行中') : c.dim('未运行')}` +
        (open ? c.dim(`  http://localhost:${service.port}`) : ''),
    );
  }
}

function runForeground(command, title) {
  return new Promise((resolve) => {
    console.log(c.dim(`\n  ${title} …\n`));
    const started = Date.now();
    const child = spawn(command, { cwd: ROOT, shell: true, stdio: 'inherit' });
    child.on('exit', (code) => {
      const seconds = ((Date.now() - started) / 1000).toFixed(0);
      console.log(
        code === 0 ? c.green(`\n  ✅ 完成，用时 ${seconds} 秒`) : c.red(`\n  ❌ 失败（${code}），用时 ${seconds} 秒`),
      );
      resolve(code === 0);
    });
  });
}

function openFolder(relative) {
  const target = join(ROOT, relative);
  if (!existsSync(target)) {
    console.log(c.yellow(`  目录不存在：${target}`));
    return;
  }
  if (IS_WIN) spawn('explorer.exe', [target], { detached: true, stdio: 'ignore' }).unref();
  else if (process.platform === 'darwin') spawn('open', [target], { detached: true, stdio: 'ignore' }).unref();
  else spawn('xdg-open', [target], { detached: true, stdio: 'ignore' }).unref();
  console.log(c.dim(`  已打开 ${target}`));
}

function tailLogs() {
  for (const service of Object.values(SERVICES)) {
    if (!existsSync(service.log)) continue;
    const lines = readFileSync(service.log, 'utf8').trim().split('\n').slice(-10).join('\n');
    console.log(c.dim(`\n  —— ${service.log.split(/[\\/]/).pop()} ——`));
    console.log(lines || c.dim('  （空）'));
  }
}

async function importMomo(rl) {
  const momo = (await rl.question('  Momo 仓库路径（含 src/content/blog）：')).trim();
  if (!momo) return;
  await runForeground(
    `cargo run --release -p scrapbook-cli -- import --momo "${momo}" --out "dev-data/momo.scrapbook" --force`,
    '导入 Momo 测试数据',
  );
}

const MENU = [
  ['1', '启动 Viewer 开发窗口', () => start('viewer')],
  ['2', '启动 Studio 开发窗口', () => start('studio')],
  ['3', '停止 Viewer', () => stop('viewer')],
  ['4', '停止 Studio', () => stop('studio')],
  ['5', '打包 Viewer 安装包', () => runForeground('pnpm app:build:viewer', '打包 Viewer NSIS')],
  ['6', '打包 Studio 安装包', () => runForeground('pnpm app:build:studio', '打包 Studio NSIS')],
  ['7', '打包两个安装包', async () => {
    if (!(await runForeground('pnpm app:build:viewer', '打包 Viewer NSIS'))) return;
    await runForeground('pnpm app:build:studio', '打包 Studio NSIS');
  }],
  ['8', '只出两个绿色版 exe', async () => {
    if (!(await runForeground('pnpm app:build:viewer:portable', '构建 Viewer exe'))) return;
    await runForeground('pnpm app:build:studio:portable', '构建 Studio exe');
  }],
  ['9', '打开测试数据目录', () => openFolder('dev-data')],
  ['a', '打开安装包目录', () => openFolder('target/release/bundle/nsis')],
  ['b', '打开示例数据库目录', () => openFolder('fixtures')],
  ['c', '重新生成示例数据库', () => runForeground('pnpm db:demo', '生成 fixtures/demo.scrapbook')],
  ['m', '导入 Momo 测试数据', (rl) => importMomo(rl)],
  ['l', '看最近日志', () => tailLogs()],
];

function printMenu() {
  console.log('');
  console.log(c.bold('  Scrapbook · 开发面板'));
  console.log(c.dim('  ────────────────────────────────────────'));
  for (const [key, label] of MENU) {
    console.log(`   ${c.cyan(key)}) ${label}`);
  }
  console.log(`   ${c.cyan('s')}) 状态    ${c.cyan('q')}) 退出`);
  console.log(c.dim('  ────────────────────────────────────────'));
}

async function main() {
  const rl = createInterface({ input: process.stdin, output: process.stdout });
  const ask = (question) => new Promise((resolve) => rl.question(question, resolve));

  console.log(c.bold('\n  Scrapbook 开发面板'));
  await status();

  for (;;) {
    printMenu();
    const answer = (await ask('  请选择 > ')).trim().toLowerCase();
    if (answer === 'q' || answer === 'quit' || answer === 'exit') break;
    if (answer === 's') {
      console.log('');
      await status();
      continue;
    }
    if (answer === 'l') {
      tailLogs();
      continue;
    }
    const item = MENU.find(([key]) => key === answer);
    if (!item) {
      console.log(c.yellow('  没有这个选项'));
      continue;
    }
    try {
      await item[2](rl);
    } catch (error) {
      console.log(c.red(`  出错：${error?.message || error}`));
    }
  }

  rl.close();
  const state = loadState();
  const running = Object.keys(state).filter((key) => SERVICES[key]);
  if (running.length) console.log(c.yellow(`\n  注意：${running.join('、')} 还在后台跑，下次打开面板按 3 / 4 停掉。`));
  console.log(c.dim('  再见。\n'));
}

main().catch((error) => {
  console.error(c.red(`面板启动失败：${error?.message || error}`));
  process.exitCode = 1;
});
