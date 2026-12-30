#!/usr/bin/env node
// The page around the game while its player is in a room with others.
const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const fs = require('node:fs/promises');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const {chromium} = require('playwright-core');
const WEB = path.resolve(__dirname, '../web');
const TYPES = {'.js': 'text/javascript', '.html': 'text/html', '.css': 'text/css'};
const executablePath = process.env.CHROMIUM_EXECUTABLE_PATH || undefined;

// Under Playwright no page is ever hidden. So this Chrome is driven by hand: it takes commands through a pipe.
async function ownChrome() {
  const home = await fs.mkdtemp(path.join(os.tmpdir(), 'room-page-'));
  const options = ['--headless=new', '--remote-debugging-pipe', '--no-sandbox', '--no-first-run', `--user-data-dir=${home}`];
  const chrome = spawn(executablePath || chromium.executablePath(), options, {stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe']});
  const [, , , input, output] = chrome.stdio;
  const waiting = new Map();
  let last = 0, rest = '';
  output.on('data', chunk => {
    const answers = (rest + chunk).split('\0');
    rest = answers.pop();
    for (const answer of answers.map(JSON.parse)) {
      waiting.get(answer.id)?.(answer);
      waiting.delete(answer.id);
    }
  });
  const send = (method, params, sessionId) => new Promise((resolve, reject) => {
    waiting.set(++last, ({result, error}) => error ? reject(Error(`${method}: ${error.message}`)) : resolve(result));
    input.write(`${JSON.stringify({id: last, method, params, sessionId})}\0`);
  });
  return {
    async open(url, source = '') {
      const {targetId} = await send('Target.createTarget', {url: 'about:blank'});
      const {sessionId} = await send('Target.attachToTarget', {targetId, flatten: true});
      await send('Page.enable', {}, sessionId);
      await send('Page.addScriptToEvaluateOnNewDocument', {source}, sessionId);
      await send('Page.navigate', {url}, sessionId);
      const run = async expression => {
        const {result, exceptionDetails} = await send('Runtime.evaluate', {expression, awaitPromise: true, returnByValue: true}, sessionId);
        if (exceptionDetails) throw Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
        return result.value;
      };
      while (await run('location.href + document.readyState') !== `${url}complete`) await new Promise(resolve => setTimeout(resolve, 50));
      return {run, show: () => send('Target.activateTarget', {targetId})};
    },
    async close() {
      chrome.kill();
      await new Promise(resolve => chrome.once('exit', resolve));
      await fs.rm(home, {recursive: true, force: true, maxRetries: 5});
    },
  };
}

// How often a page draws within three seconds.
const DRAWINGS = `new Promise(resolve => {
  let count = 0;
  const draw = () => { count += 1; requestAnimationFrame(draw); };
  requestAnimationFrame(draw);
  setTimeout(() => resolve({count, isHidden: document.hidden}), 3000);
})`;

// Graphics that take 400 ms for every picture.
const SLOW_GRAPHICS = `window.GPUAdapter ??= class {};
GPUAdapter.prototype.requestDevice = async () => ({
  lost: new Promise(() => {}),
  queue: {onSubmittedWorkDone: () => new Promise(resolve => setTimeout(resolve, 400))},
});`;

// How long an answer from outside is on its way, in milliseconds, after three seconds of drawings that take 300 each.
const ANSWER = `new Promise(resolve => {
  const draw = () => {
    for (const end = performance.now() + 300; performance.now() < end;);
    requestAnimationFrame(draw);
  };
  requestAnimationFrame(draw);
  setTimeout(async () => {
    const asked = performance.now();
    await fetch(location.href);
    resolve(performance.now() - asked);
  }, 3000);
})`;

async function main() {
  const server = http.createServer(async (request, response) => {
    const name = new URL(request.url, 'http://page').pathname.slice(1) || 'index.html';
    response.setHeader('Content-Type', TYPES[path.extname(name)] || 'application/octet-stream');
    try { response.end(await fs.readFile(path.join(WEB, name))); } catch { response.writeHead(404).end(); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const home = `http://127.0.0.1:${server.address().port}/?lang=en`;
  // The game writes on its canvas in which room its player is, and as what.
  const goInto = (room, role = 'guest') => `Object.assign(document.querySelector('canvas').dataset, ${JSON.stringify({role, room})})`;
  const chrome = await ownChrome();
  const browser = await chromium.launch({executablePath, headless: true});
  try {
    const page = await chrome.open(home, SLOW_GRAPHICS), other = await chrome.open('about:blank');
    for (const [room, least, most] of [['', 0, 0], ['482BC0C8', 15, 40]]) {
      await page.show();
      await page.run(goInto(room));
      await other.show();
      const {count, isHidden} = await page.run(DRAWINGS);
      assert.equal(isHidden, true);
      assert.ok(count >= least && count <= most, `${count} drawings in the room "${room}"`);
    }
    console.log('PASS a page that nobody looks at sleeps, unless others in a room wait for it');

    await page.run('GPUAdapter.prototype.requestDevice().then(() => null)');
    const {count} = await page.run(DRAWINGS);
    assert.ok(count > 0 && count <= 8, `${count} drawings for slow graphics`);
    console.log('PASS a page that nobody looks at draws no faster than the graphics can');

    const wait = await page.run(ANSWER);
    assert.ok(wait < 1500, `an answer took ${Math.round(wait)} ms`);
    console.log('PASS slow drawing does not keep a page that nobody looks at from hearing the others');

    const context = await browser.newContext({serviceWorkers: 'block', permissions: ['clipboard-read', 'clipboard-write']});
    const player = await context.newPage();
    const isBusy = () => player.locator('#start').isDisabled();
    await player.goto(home);
    await player.evaluate(goInto(''));
    await player.evaluate(goInto('482BC0C8'));
    await player.waitForURL(/[?&]room=482BC0C8$/);
    await player.evaluate(() => window.rtsCopyLink());
    const link = await player.evaluate(() => navigator.clipboard.readText());
    assert.equal(link, player.url());
    console.log('PASS the address of the page leads to the room, and can be copied');

    await player.reload();
    assert.equal(await player.evaluate(() => window.rtsIsBack), true);
    assert.equal(await isBusy(), true);
    console.log('PASS the game starts by itself for a player who was in a room before the page was loaded anew');

    await player.goto(home);
    await player.goto(link);
    assert.equal(await player.evaluate(() => window.rtsIsBack), false);
    assert.equal(await isBusy(), false);
    assert.match(await player.locator('#subtitle').innerText(), /friend/);
    await player.evaluate(goInto('482BC0C8'));
    await player.evaluate(goInto(''));
    await player.waitForURL(home);
    console.log('PASS somebody who follows the link is asked first, and leaving the room clears the address');

    await player.evaluate(goInto('482BC0C8', 'host'));
    await player.waitForURL(link);
    await player.reload();
    assert.equal(player.url(), home);
    assert.equal(await isBusy(), false);
    assert.doesNotMatch(await player.locator('#subtitle').innerText(), /friend/);
    console.log('PASS the room of a host is gone when the page is loaded anew');
  } finally {
    await browser.close();
    await chrome.close();
    server.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
