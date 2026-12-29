import { createDownloadUI } from './downloads.js';
// Startup-only resource preparation and explicit updates. Never reload a live run.
const card = document.querySelector('#cache-card');
const label = document.querySelector('#cache-status');
const meter = document.querySelector('#cache-progress');
const update = document.querySelector('#cache-update');
const later = document.querySelector('#cache-later');
const start = document.querySelector('#start');
const encoding = typeof DecompressionStream === 'function' ? 'gzip' : 'raw';
let language = 'en';
let registration;
let active;
let candidate;
let started = false;
let busy = false;
let dismissed = false;
let state = 'checking';
let amount = 0;
let total = 0;
const copy = {
  en: {
    checking: 'Looking at what is saved…',
    first: 'The battlefields are downloaded once, before your first battle.',
    ready: 'Saved on this device',
    available: () => total === 0 ? 'A new version is ready' : `A new version is there · ${total < 104858 ? "< 0.1" : mb(total)} MB`,
    progress: () => `Downloading · ${mb(amount)} / ${mb(total)} MB`,
    switching: 'Restarting with the new version…',
    error: 'The download stopped. Check your connection and free space, then try again.',
    updateError: 'The update failed. Your version still works; try again when you are connected.',
    unsupported: 'This browser cannot save the game: it needs a connection.',
    update: 'Update', cachedUpdate: 'Use the new version', later: 'Later', retry: 'Try again',
  },
  'zh-CN': {
    checking: '正在检查已保存的内容…',
    first: '战场内容只需下载一次，在第一场战斗前进行。',
    ready: '已保存在本机',
    available: () => total === 0 ? '新版本已就绪' : `发现新版本 · ${total < 104858 ? "小于 0.1" : mb(total)} MB`,
    progress: () => `正在下载 · ${mb(amount)} / ${mb(total)} MB`,
    switching: '正在用新版本重新启动…',
    error: '下载中断，请检查网络和可用空间后重试。',
    updateError: '更新未完成，当前版本仍可使用。联网后可重试。',
    unsupported: '当前浏览器无法保存游戏，需要联网游玩。',
    update: '更新', cachedUpdate: '使用新版', later: '稍后', retry: '重试',
  },
};
function mb(bytes) { return (bytes / 1048576).toFixed(1); }
function render() {
  const text = copy[language];
  const value = text[state];
  label.textContent = typeof value === 'function' ? value() : value;
  card.hidden = started;
  const offer = !dismissed && !busy && candidate && ['available', 'updateError'].includes(state);
  update.hidden = !offer;
  later.hidden = !offer;
  update.textContent = text[state === 'updateError' ? 'retry' : total === 0 ? 'cachedUpdate' : 'update'];
  later.textContent = text.later;
  meter.hidden = state !== 'progress';
  meter.max = Math.max(1, total);
  meter.value = amount;
  meter.setAttribute('aria-label', label.textContent);
}
export function setCacheLanguage(value) { language = value === 'zh-CN' ? value : 'en'; render(); downloads.render(); }
function request(worker, type, onProgress, timeout = 15000, target = 'latest', groups) {
  return new Promise((resolve, reject) => {
    const channel = new MessageChannel();
    let timer;
    const arm = () => {
      clearTimeout(timer);
      timer = setTimeout(() => finish(new Error('Resource worker timed out')), timeout);
    };
    const finish = (error, value) => {
      clearTimeout(timer); channel.port1.close();
      if (error) reject(error); else resolve(value);
    };
    channel.port1.onmessage = ({ data }) => {
      if (data.type === 'PROGRESS') { arm(); onProgress?.(data); }
      else if (data.type === 'ERROR') finish(new Error(data.message || data.error || 'Resource preparation failed'));
      else finish(null, data);
    };
    arm();
    try { worker.postMessage({ type, target, groups, wasmEncoding: encoding }, [channel.port2]); }
    catch (error) { finish(error); }
  });
}
async function inspect(worker, target = 'latest') {
  if (!worker) return null;
  try {
    const result = await request(worker, 'STATUS', null, 3000, target);
    return result.version ? result : null;
  } catch { return null; }
}
async function discover() {
  if (started || busy || !registration) return;
  const current = registration.active;
  const currentStatus = await inspect(current, 'current');
  if (currentStatus) active = current;
  const waiting = registration.waiting || current;
  const next = await inspect(waiting);
  if (started || busy) return;
  if (next && currentStatus && next.version !== currentStatus.version) {
    candidate = waiting;
    if (!dismissed) { total = next.downloadBytes; state = 'available'; }
  } else {
    candidate = null;
    state = currentStatus?.ready ? 'ready' : 'first';
  }
  render();
}
function watch(worker) {
  worker?.addEventListener('statechange', () => { void discover(); });
}
const connected = (async () => {
  if (!('serviceWorker' in navigator) || !window.isSecureContext) {
    state = 'unsupported'; render(); return null;
  }
  try {
    try {
      registration = await navigator.serviceWorker.register('./sw.js', { scope: './', updateViaCache: 'none' });
    } catch (error) {
      registration = await navigator.serviceWorker.getRegistration('./');
      if (!registration) throw error;
    }
    watch(registration.installing);
    registration.addEventListener('updatefound', () => watch(registration.installing));
    navigator.serviceWorker.addEventListener('controllerchange', () => { void discover(); });
    await discover();
    return registration;
  } catch (error) {
    console.warn('Local game cache unavailable', error);
    state = 'unsupported'; render(); return null;
  }
})();
async function installedWorker() {
  const reg = await connected;
  if (!reg) return null;
  // The active match already verified and pinned its controlling worker.
  if (started && navigator.serviceWorker.controller) return navigator.serviceWorker.controller;
  if (reg.installing) {
    await new Promise((resolve, reject) => {
      const worker = reg.installing;
      const timer = setTimeout(() => reject(new Error('Installation timed out')), 30000);
      const changed = () => {
        if (['installed', 'activated', 'redundant'].includes(worker.state)) {
          clearTimeout(timer); resolve();
        }
      };
      worker.addEventListener('statechange', changed); changed();
    });
  }
  const worker = reg.active;
  if (await inspect(worker)) return worker;
  // Migrate the former network-only worker before loading the game engine.
  // First installation may activate while STATUS is in flight. Keep the object
  // we inspected: registration.waiting becomes null after activation.
  const waiting = reg.waiting;
  if (await inspect(waiting)) return waiting;
  throw new Error('Resource worker is not ready');
}
function progress(data) {
  state = 'progress'; amount = data.received; total = data.total; render();
}
async function prepare(worker, target = 'current', groups) {
  const status = await request(worker, 'STATUS', null, 15000, target, groups);
  if (!status.ready) {
    amount = 0; total = status.downloadBytes; state = 'progress'; render();
    await request(worker, 'PREPARE', progress, 120000, target, groups);
  }
  // Best effort: the browser ultimately decides whether persistent storage is granted.
  try { await navigator.storage?.persist?.(); } catch { /* cache still works */ }
}
async function switchVersion(worker, resumeStart) {
  if (resumeStart) {
    try { sessionStorage.setItem('open-rts-cache-resume-start', '1'); } catch { /* user can tap Start */ }
  }
  state = 'switching'; render();
  await request(worker, 'ACTIVATE');
  if (worker.state !== 'activated') {
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Activation timed out')), 20000);
      const changed = () => {
        if (worker.state === 'activated') { clearTimeout(timer); resolve(); }
      };
      worker.addEventListener('statechange', changed); changed();
    });
  }
  location.reload();
  // Prevent the current page from starting old JS while navigation is pending.
  await new Promise(() => {});
}
export async function prepareGameCache() {
  busy = true; render();
  try {
    const worker = await installedWorker();
    if (!worker) return false;
    await prepare(worker, 'current', ['core']);
    if (worker === registration.waiting) await switchVersion(worker, true);
    active = worker; state = 'ready'; return true;
  } catch (error) {
    state = 'error'; throw error;
  } finally { busy = false; render(); }
}
export function markGameStarted() { started = true; render(); }
export function consumeCacheResume() {
  try {
    const resume = sessionStorage.getItem('open-rts-cache-resume-start') === '1';
    sessionStorage.removeItem('open-rts-cache-resume-start'); return resume;
  } catch { return false; }
}
update.addEventListener('click', async () => {
  if (busy || started || !candidate) return;
  busy = true; start.disabled = true; render();
  try { await prepare(candidate, 'latest'); await switchVersion(candidate, false); }
  catch (error) { console.warn('Game update not activated', error); state = 'updateError'; }
  finally { busy = false; start.disabled = false; render(); }
});
later.addEventListener('click', async () => {
  dismissed = true; state = (await inspect(active, 'current'))?.ready ? 'ready' : 'first'; render();
});
window.addEventListener('online', () => {
  if (!started && !busy) registration?.update().then(discover).catch(() => {});
});
const downloads = createDownloadUI({worker: installedWorker, request, language: () => language});
render();
