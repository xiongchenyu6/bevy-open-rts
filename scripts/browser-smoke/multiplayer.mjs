// Two browsers in one match: one opens a room and looks at another page, the other finds the room in
// the list, turns round and comes back with its code. In the middle of the battle its page is loaded
// anew, and it gives up. For the next match it follows the link to the room.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { Game, isSoftware, launchOptions, optionsOf, patience, report } from "./game.mjs";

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

// Playwright keeps every page awake. So the page only hears that nobody looks at it: it has to go on by itself then,
// which `tools/test_room_page.cjs` checks in a Chrome that lets pages sleep.
const lookAway = (page, isHidden) => page.evaluate((isHidden) => {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden });
  document.dispatchEvent(new Event("visibilitychange"));
}, isHidden);

async function linkFrom(host) {
  for (const end = Date.now() + patience; Date.now() < end;) {
    await host.press("Copy link");
    await host.page.waitForTimeout(2_000);
    const link = await host.page.evaluate(() => navigator.clipboard.readText());
    if (link.includes("room=")) return link;
  }
  throw new Error("No link has been copied");
}

const result = { passed: false };
const games = [];
// Two processes: Chrome slows down a page that is not in front.
const browsers = await Promise.all([1, 2].map(() => chromium.launch(launchOptions)));
try {
  games.push(...await Promise.all(browsers.map(async (browser) => {
    const permissions = ["clipboard-read", "clipboard-write"];
    const context = await browser.newContext({ ...optionsOf("desk"), permissions });
    if (forceRelay) await context.addInitScript(useRelayOnly);
    const game = await Game.open(context, "desk", service);
    await game.goes("Online", (marks) => marks.appScreen === "OnlineLobby");
    await game.download();
    return game;
  })));
  const [host, guest] = games;
  await host.page.locator("#player-name").fill("Commander Keen");
  await guest.page.locator("#player-name").fill("欧阳昊");
  result.guestLooks = await guest.frame("no-rooms");
  result.room = (await host.goes("Create room", (marks) => marks.room)).room;
  // Whoever has opened a room goes and tells somebody. It stays open meanwhile.
  await lookAway(host.page, true);
  // The room is in the list without anybody asking for it, and nowhere else has the guest its code.
  await guest.goes("First room", (marks) => marks.room === result.room);
  await host.until((marks) => marks.ready === "1/2");
  await lookAway(host.page, false);
  result.hostRoom = await host.frame("room");
  await guest.goes("Leave", (marks) => !marks.room);
  await host.until((marks) => marks.ready === "1/1");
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
  // The page of the guest is loaded anew. It goes back into the battle without being asked.
  const clock = Number((await guest.marks()).match.split(" ")[1]);
  await guest.page.reload({ waitUntil: "domcontentloaded" });
  await guest.plays(clock + 1);
  await guest.until((marks) => marks.curtain === "up");
  await guest.frame("back-again");
  // Its orders still count.
  await guest.page.keyboard.press("Escape", { delay: 200 });
  await guest.press("Surrender");
  await guest.goes("Yes", (marks) => marks.match?.startsWith("HumanDefeat"));
  result.end = (await host.until((marks) => marks.match?.startsWith("HumanVictory"))).match;
  await host.frame("victory");
  // Where Chrome draws on the processor, its drawing process crashes soon after a battle has been left.
  if (!isSoftware) {
    // The room is still there for the next one.
    await host.goes("Back to the room", (marks) => marks.appScreen === "OnlineLobby");
    await guest.until((marks) => marks.appScreen === "OnlineLobby");
    await guest.goes("Leave", (marks) => !marks.room);
    await host.until((marks) => marks.room === result.room && marks.ready === "1/1");
    const link = await linkFrom(host);
    assert.equal(new URL(link).searchParams.get("room"), result.room);
    const friend = await Game.open(guest.page.context(), "desk", service, link);
    await friend.goes("Join", (marks) => marks.room === result.room);
    await host.until((marks) => marks.ready === "1/2");
  }
  assert.deepEqual(games.map((game) => game.problems), [[], []]);
  result.passed = true;
} finally {
  await Promise.allSettled(browsers.map((browser) => browser.close()));
  report("multiplayer", { ...result, problems: games.map((game) => game.problems) });
}
