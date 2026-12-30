// A player at a desk starts a battle against the computer, closes the page and goes on later.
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
  const clockOf = (marks) => Number(marks.match.split(" ")[1]);
  result.left = clockOf(await game.marks());
  await game.comeBack();
  result.title = await game.frame("title");
  await game.goes("Continue", (marks) => marks.appScreen === "InMatch");
  result.found = clockOf(await game.until((marks) => clockOf(marks) > 0));
  assert.ok(Math.abs(result.found - result.left) <= 5, `${result.found} instead of ${result.left}`);
  await game.plays(result.found + 10);
  result.continued = await game.frame("continued");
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
