// Two browsers in one match: one opens a room, the other types its code, and then goes away.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { Game, launchOptions, optionsOf, report } from "./game.mjs";

const service = process.env.OPEN_BEVY_LOCAL_SERVICE;
const forceRelay = process.env.OPEN_BEVY_FORCE_RELAY === "1";

// Lets the browser use nothing but the relay, and keeps the connections, so that they can be asked.
function useRelayOnly() {
  window.connections = [];
  const Direct = window.RTCPeerConnection;
  window.RTCPeerConnection = class extends Direct {
    constructor(configuration) {
      super({ ...configuration, iceTransportPolicy: "relay" });
      window.connections.push(this);
    }
  };
}

const routesOf = (page) => page.evaluate(() => Promise.all(window.connections.map(async (connection) => {
  const stats = new Map();
  (await connection.getStats()).forEach((entry) => stats.set(entry.id, entry));
  const transport = [...stats.values()].find((entry) => entry.selectedCandidatePairId);
  const pair = stats.get(transport?.selectedCandidatePairId);
  return {
    state: connection.connectionState,
    local: stats.get(pair?.localCandidateId)?.candidateType,
    remote: stats.get(pair?.remoteCandidateId)?.candidateType,
    sent: pair?.bytesSent ?? 0,
    received: pair?.bytesReceived ?? 0,
  };
})));

const result = { passed: false };
const games = [];
// Two processes: Chrome slows down a page that is not in front.
const browsers = await Promise.all([1, 2].map(() => chromium.launch(launchOptions)));
try {
  games.push(...await Promise.all(browsers.map(async (browser) => {
    const context = await browser.newContext(optionsOf("desk"));
    if (forceRelay) await context.addInitScript(useRelayOnly);
    const game = await Game.open(context, "desk", service);
    await game.goes("Online", (marks) => marks.appScreen === "OnlineLobby");
    await game.download();
    return game;
  })));
  const [host, guest] = games;
  result.room = (await host.goes("Create room", (marks) => marks.room)).room;
  await guest.page.keyboard.type(result.room, { delay: 200 });
  await guest.goes("Join", (marks) => marks.room === result.room);
  await guest.goes("Ready", (marks) => marks.ready === "2/2");
  await host.goes("Start", (marks) => marks.appScreen === "InMatch");
  // The clock of the match is slow where processors draw: a picture takes seconds, and moves it by a quarter of one.
  await Promise.all(games.map((game) => game.plays(5)));
  result.host = await host.frame("host");
  result.guest = await guest.frame("guest");
  if (forceRelay) {
    result.routes = await Promise.all(games.map((game) => routesOf(game.page)));
    for (const routes of result.routes) {
      const open = routes.filter((route) => route.state === "connected");
      assert.ok(open.length > 0, "no connection");
      for (const route of open) {
        assert.deepEqual([route.local, route.remote], ["relay", "relay"]);
        assert.ok(route.sent > 0 && route.received > 0);
      }
    }
  }
  assert.deepEqual(games.map((game) => game.problems), [[], []]);
  // Whoever goes away for too long has lost.
  await browsers[1].close();
  result.end = (await host.until((marks) => marks.match?.startsWith("HumanVictory"))).match;
  await host.frame("victory");
  result.passed = true;
} finally {
  await Promise.allSettled(browsers.map((browser) => browser.close()));
  report("multiplayer", { ...result, problems: games.map((game) => game.problems) });
}
