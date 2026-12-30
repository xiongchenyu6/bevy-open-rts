#!/usr/bin/env node
// The page around the game where a browser has no picture to give, and on a phone that is held upright.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const http = require('node:http');
const path = require('node:path');
const {gzipSync} = require('node:zlib');
const {chromium} = require('playwright-core');
const WEB = path.resolve(__dirname, '../web');
const TYPES = {'.js': 'text/javascript', '.html': 'text/html', '.css': 'text/css'};
// Stands in for the game: it is there at once.
const ENGINE = `export default async () => {
  Object.assign(document.querySelector('canvas').dataset, {assetsTotal: '1', assetsDone: '1', gameAssetsReady: 'true'});
};`;

async function main() {
  const server = http.createServer(async (request, response) => {
    const name = new URL(request.url, 'http://page').pathname.slice(1) || 'index.html';
    response.setHeader('Content-Type', TYPES[path.extname(name)] || 'application/octet-stream');
    if (name === 'pkg/bevy_open_rts.js') { response.end(ENGINE); return; }
    if (name === 'pkg/bevy_open_rts_bg.wasm.gz') { response.end(gzipSync(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))); return; }
    try { response.end(await fs.readFile(path.join(WEB, name))); } catch { response.writeHead(404).end(); }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const browser = await chromium.launch({executablePath: process.env.CHROMIUM_EXECUTABLE_PATH || undefined, headless: true});
  // Opens the page in a browser whose graphics card answers from the given question on. 0 is a browser without WebGPU.
  const NEVER = 1e9;
  async function open(answersFrom, options = {}) {
    const context = await browser.newContext({viewport: {width: 1280, height: 800}, serviceWorkers: 'block', ...options});
    await context.addInitScript(answersFrom => {
      let asked = 0;
      const gpu = {requestAdapter: async () => ++asked >= answersFrom ? {} : null};
      Object.defineProperty(navigator, 'gpu', {value: answersFrom ? gpu : undefined});
    }, answersFrom);
    const page = await context.newPage();
    await page.clock.install();
    await page.goto(`http://127.0.0.1:${server.address().port}/?lang=en`);
    return page;
  }
  const status = page => page.locator('#status').innerText();
  const plays = page => page.evaluate(() => document.body.classList.contains('playing'));
  try {
    let page = await open(0);
    await page.locator('#start').click();
    await page.locator('#status').filter({hasText: 'WebGPU'}).waitFor();
    assert.equal(await page.locator('#start').innerText(), 'Try again');
    console.log('PASS a browser without WebGPU is told which ones have it');

    page = await open(3);
    await page.locator('#start').click();
    await page.locator('#status').filter({hasText: 'graphics card'}).waitFor();
    assert.doesNotMatch(await status(page), /browser|WebGPU/);
    assert.equal(await plays(page), false);
    await page.clock.runFor(5000);
    await page.waitForFunction(() => document.body.classList.contains('playing'));
    console.log('PASS the game starts by itself as soon as the graphics card answers again');

    page = await open(NEVER);
    await page.locator('#start').click();
    await page.locator('#status').filter({hasText: 'Trying again'}).waitFor();
    await page.clock.runFor(90_000);
    await page.locator('#status').filter({hasText: 'restart the browser'}).waitFor();
    assert.equal(await page.locator('#start').isEnabled(), true);
    console.log('PASS after a minute without an answer the page says what helps');

    page = await open(1, {viewport: {width: 390, height: 844}, hasTouch: true, isMobile: true});
    await page.locator('#start').tap();
    await page.waitForFunction(() => document.body.classList.contains('playing'));
    await page.evaluate(() => {
      window.beneath = 0;
      for (const kind of ['pointerdown', 'touchstart', 'mousedown', 'click']) {
        document.querySelector('#game-surface').addEventListener(kind, () => { window.beneath += 1; }, true);
      }
    });
    await page.clock.runFor(1000);
    for (const [x, y] of [[20, 20], [195, 422], [100, 300], [370, 820]]) await page.touchscreen.tap(x, y);
    assert.equal(await page.evaluate(() => window.beneath), 0, 'The game was touched beneath the notice');
    await page.setViewportSize({width: 844, height: 390});
    await page.locator('#rotate').waitFor({state: 'hidden'});
    await page.touchscreen.tap(200, 200);
    assert.ok(await page.evaluate(() => window.beneath) > 0);
    console.log('PASS nothing beneath the notice on an upright phone can be touched');
  } finally {
    await browser.close();
    server.close();
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
