// Contextual chapter preparation and offline management, reached through settings.
export function createDownloadUI({worker, request, language}) {
  const dialog = document.createElement('dialog');
  dialog.id = 'downloads-dialog';
  dialog.setAttribute('aria-labelledby', 'downloads-title');
  dialog.innerHTML = `<h2 id="downloads-title"></h2><p id="downloads-summary" aria-live="polite"></p><progress id="downloads-meter" hidden></progress><div id="downloads-groups"></div><p id="downloads-note"></p><div class="actions"><button id="downloads-confirm" class="main" type="button"></button><button id="downloads-remove" type="button"></button><button id="downloads-close" type="button"></button></div>`;
  document.body.append(dialog);
  window.rtsDownloadsOpen = false;
  dialog.addEventListener('close', () => { window.rtsDownloadsOpen = false; });
  const title = dialog.querySelector('h2'), summary = dialog.querySelector('#downloads-summary');
  const meter = dialog.querySelector('progress'), groups = dialog.querySelector('#downloads-groups');
  const note = dialog.querySelector('#downloads-note'), confirm = dialog.querySelector('#downloads-confirm');
  const remove = dialog.querySelector('#downloads-remove'), close = dialog.querySelector('#downloads-close');
  const text = {
    en: {chapter: 'Get the battlefields', manage: 'Play offline', checking: 'Looking at what is saved…',
      size: n => `${n} to download`, decoding: 'Setting up the battlefield…', ready: 'Everything is saved. You can play without a connection.',
      shared: 'Needed once for all maps, units and missions. After that, battles against the computer work without a connection.',
      optional: 'Save the whole game on this device to play it without a connection. Only what is missing is downloaded.',
      progress: (a,b) => `Downloading · ${a} / ${b}`, error: 'The download stopped. Check your connection and free space, then try again: it continues where it was.',
      unavailable: 'This browser cannot save the game. The battle loads from the net each time.',
      online: 'Continue', download: 'Download and play', all: 'Download everything', retry: 'Try again',
      close: 'Back', cancel: 'Stop', clear: 'Free the space',
      protected: 'A battle is still open. Close other windows of the game and return to the main menu first.',
      removed: 'The battlefields are removed. Your progress is kept.',
      core: 'Game and menus', combat: 'Battlefields and units', optionalGroup: 'Licences',
      saved: 'saved', missing: 'not saved'},
    'zh-CN': {chapter: '下载战场', manage: '离线游玩', checking: '正在检查已保存的内容…',
      size: n => `需要下载 ${n}`, decoding: '正在布置战场…', ready: '已全部保存，可以离线游玩。',
      shared: '所有地图、单位和任务只需下载一次，之后对战电脑无需联网。',
      optional: '把整个游戏保存到本机，无需联网也能游玩。只下载缺少的部分。',
      progress: (a,b) => `正在下载 · ${a} / ${b}`, error: '下载中断。请检查网络和可用空间后重试，会从中断处继续。',
      unavailable: '当前浏览器无法保存游戏，每次战斗都需联网加载。',
      online: '继续', download: '下载并开始', all: '全部下载', retry: '重试', close: '返回', cancel: '停止',
      clear: '释放空间', protected: '仍有战斗在进行。请关闭其他游戏窗口，并先返回主菜单。',
      removed: '战场内容已移除，游戏进度已保留。',
      core: '游戏与菜单', combat: '战场与单位', optionalGroup: '许可文件', saved: '已保存', missing: '未保存'},
  };
  const bytes = n => n < 1048576 ? `${Math.ceil(n / 1024)} KB` : `${(n / 1048576).toFixed(1)} MB`;
  let mode = 'manage', stage = 0, status = null, phase = 'checking', busy = false;
  let received = 0, total = 0, generation = 0, currentWorker;
  function render() {
    const t = text[language()] || text.en;
    title.textContent = t[mode === 'chapter' ? 'chapter' : 'manage'];
    summary.textContent = phase === 'progress' ? t.progress(bytes(received), bytes(total)) :
      ['decoding','error','protected','removed','unavailable'].includes(phase) ? t[phase] :
      !status ? t.checking : status.downloadBytes ? t.size(bytes(status.downloadBytes)) : t.ready;
    note.textContent = t[mode === 'chapter' ? 'shared' : 'optional'];
    confirm.textContent = phase === 'unavailable' ? t.online : phase === 'error' ? t.retry : t[mode === 'chapter' ? 'download' : 'all'];
    confirm.hidden = mode === 'manage' && (status?.ready === true || phase === 'unavailable');
    confirm.disabled = busy || phase === 'checking' || phase === 'decoding';
    close.textContent = t[busy ? 'cancel' : 'close'];
    remove.textContent = t.clear;
    remove.hidden = mode !== 'manage'; remove.disabled = busy || !status;
    meter.hidden = phase !== 'progress'; meter.max = Math.max(1,total); meter.value = received;
    groups.replaceChildren();
    if (mode === 'manage' && status) {
      for (const group of status.groups || []) {
        const row = document.createElement('p');
        row.textContent = `${t[group.id === 'optional' ? 'optionalGroup' : group.id] || group.id} · ${group.ready ? t.saved : t.missing} · ${bytes(group.totalBytes - group.downloadBytes)} / ${bytes(group.totalBytes)}`;
        groups.append(row);
      }
    }
  }
  async function rpc(type, onProgress, selected) {
    currentWorker = await worker();
    if (!currentWorker) throw new Error('OFFLINE_STORAGE_UNAVAILABLE');
    return request(currentWorker, type, onProgress, type === 'PREPARE' ? 120000 : 15000, 'client', selected);
  }
  let pinQueue = Promise.resolve();
  function pinGroups(selected) {
    pinQueue = pinQueue.catch(() => {}).then(() => rpc('PIN_GROUPS', null, selected));
    return pinQueue;
  }
  async function finishChapter(id) {
    await pinGroups(['combat']);
    if (id !== generation) return;
    window.rtsMatchDownload = {stage, status: 'ready'};
    phase = 'decoding'; render();
  }
  // While it could not be pressed the browser gave the focus to the way back.
  function offer() { if (mode === 'chapter' && dialog.open) confirm.focus(); }
  function open() {
    if (dialog.open) return;
    window.rtsDownloadsOpen = true; dialog.showModal();
  }
  // Without storage every battle loads from the net. Saying so once is enough.
  let isToldOnline = false;
  async function show(nextMode, nextStage = 0) {
    if (busy) return;
    const id = ++generation;
    mode = nextMode; stage = nextStage; status = null; phase = 'checking';
    if (mode === 'chapter') window.rtsMatchDownload = {stage, status: 'downloading'};
    else { render(); open(); }
    try {
      const result = await rpc('STATUS', null, mode === 'chapter' ? ['combat'] : ['all']);
      if (id !== generation) return;
      status = result;
      phase = 'ready';
      // Whoever has everything is not asked.
      if (mode === 'chapter' && status.ready) return await finishChapter(id);
    } catch (error) {
      if (id !== generation) return;
      console.warn('Resource status unavailable', error); phase = error.message === 'OFFLINE_STORAGE_UNAVAILABLE' ? 'unavailable' : 'error';
      if (phase === 'unavailable' && mode === 'chapter' && isToldOnline) { window.rtsMatchDownload = {stage, status: 'ready'}; return; }
    }
    render();
    open();
    offer();
  }
  confirm.addEventListener('click', async () => {
    if (busy) return;
    if (phase === 'unavailable' && mode === 'chapter') {
      isToldOnline = true;
      window.rtsMatchDownload = {stage, status: 'ready'}; phase = 'decoding'; render(); return;
    }
    const id = generation; busy = true; phase = 'progress'; received = 0; total = status?.downloadBytes || 0; render();
    try {
      const result = await rpc('PREPARE', data => {
        if (id !== generation) return;
        received = data.received; total = data.total; render();
      }, mode === 'chapter' ? ['combat'] : ['all']);
      if (id !== generation) return;
      status = result;
      phase = 'ready';
      if (mode === 'chapter') await finishChapter(id);
    } catch (error) {
      if (id !== generation) return;
      console.warn('Resources remain incomplete', error); phase = 'error';
    } finally { if (id === generation) { busy = false; render(); offer(); } }
  });
  async function back() {
    const wasBusy = busy;
    generation++;
    busy = false;
    if (mode === 'chapter') {
      window.rtsMatchDownload = {stage, status: 'cancelled'};
      void pinGroups([]).catch(() => {});
    }
    dialog.close();
    if (wasBusy && currentWorker) await request(currentWorker, 'CANCEL').catch(() => {});
  }
  close.addEventListener('click', () => { void back(); });
  dialog.addEventListener('cancel', event => { event.preventDefault(); void back(); });
  remove.addEventListener('click', async () => {
    busy = true; render();
    try {
      await rpc('REMOVE_GROUPS', null, ['combat','optional']);
      status = await rpc('STATUS', null, ['all']); phase = 'removed';
    } catch { phase = 'protected'; }
    finally { busy = false; render(); }
  });
  window.rtsAssetsDecoded = () => { dialog.close(); };
  window.rtsAssetsFailed = () => { window.rtsMatchDownload = {stage, status: 'error'}; phase = 'error'; render(); };
  window.rtsPrepareMatch = stage => { void show('chapter', stage); };
  window.rtsOpenDownloads = () => { void show('manage'); };
  window.rtsReleaseMatch = () => pinGroups([]).catch(() => {});
  return {render};
}
