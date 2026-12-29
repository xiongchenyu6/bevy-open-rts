// A player with a phone: the battle is downloaded once and can then be played without a connection.
import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright-core";
import { Game, launchOptions, optionsOf, report } from "./game.mjs";

const profile = mkdtempSync(join(tmpdir(), "open-rts-offline-"));
const result = { passed: false };
let context;

async function visit(isOffline) {
  context = await chromium.launchPersistentContext(profile, { ...launchOptions, ...optionsOf("phone") });
  await context.setOffline(isOffline);
  const game = await Game.open(context, "phone");
  await game.goes("Skirmish", (marks) => marks.appScreen === "SkirmishSetup");
  return game;
}

try {
  const online = await visit(false);
  result.setup = await online.frame("phone-setup");
  await online.goes("Start", (marks) => marks.appScreen === "InMatch");
  await online.page.locator("#downloads-confirm:enabled").waitFor();
  result.offer = await online.page.locator("#downloads-dialog").innerText();
  await online.frame("phone-offer");
  // Whoever does not want to download is back in the menu.
  await online.page.locator("#downloads-close").click();
  await online.until((marks) => marks.appScreen === "MainMenu");
  await online.goes("Skirmish", (marks) => marks.appScreen === "SkirmishSetup");
  await online.goes("Start", (marks) => marks.appScreen === "InMatch");
  await online.download();
  await online.plays(5);
  result.battle = await online.frame("phone-battle");
  assert.deepEqual(online.problems, []);
  await context.close();

  const offline = await visit(true);
  await offline.goes("Start", (marks) => marks.appScreen === "InMatch");
  await offline.plays(5);
  result.offline = await offline.frame("phone-offline");
  result.passed = true;
  result.offlineProblems = offline.problems;
} finally {
  await context?.close();
  report("offline", result);
}
