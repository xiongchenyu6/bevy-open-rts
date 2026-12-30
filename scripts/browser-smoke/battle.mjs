// A player at a desk starts a battle against the computer.
import assert from "node:assert/strict";
import { chromium } from "playwright-core";
import { Game, launchOptions, optionsOf, patience, report } from "./game.mjs";

const browser = await chromium.launch(launchOptions);
const result = { passed: false };
let game;
try {
  game = await Game.open(await browser.newContext(optionsOf("desk")), "desk");
  result.menu = await game.frame("menu");
  await game.goes("Skirmish", (marks) => marks.appScreen === "SkirmishSetup");
  result.setup = await game.frame("setup");
  await game.goes("Start", (marks) => marks.appScreen === "InMatch");
  await game.download();
  // By then a slow computer has found the resolution that it can draw.
  await game.plays(15);
  result.battle = await game.frame("battle");
  result.speed = await game.speed();
  assert.deepEqual(game.problems, []);
  // A page whose picture the browser has taken away says so, and opens again.
  await (await browser.newBrowserCDPSession()).send("Browser.crashGpuProcess").catch(() => {});
  await game.page.locator("#lost-again").click({ timeout: patience });
  await game.page.locator("#start:enabled").waitFor({ timeout: patience });
  result.passed = true;
} finally {
  await browser.close();
  report("battle", { ...result, problems: game?.problems });
}
