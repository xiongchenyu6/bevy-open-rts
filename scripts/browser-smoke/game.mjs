// The real game in a real browser: how the tests start it, read its marks and press its controls.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { captureVisibleFrame } from "./visible_frame.mjs";

const gameUrl = process.env.OPEN_BEVY_GAME_URL ?? "http://127.0.0.1:8080/";
const output = resolve(process.env.OPEN_BEVY_BROWSER_OUTPUT ?? "target/browser-tests");
// Minutes pass before a battle is there where the processor does the drawing.
export const patience = Number(process.env.OPEN_BEVY_PATIENCE_MS ?? 300_000);

// There is no graphics card, and Chrome draws on the processor.
export const isSoftware = process.env.OPEN_BEVY_SOFTWARE_WEBGPU === "1";

const drawing = isSoftware
  ? [
      // With --use-angle=vulkan a machine without a graphics card loses the device and shows nothing.
      "--use-angle=swiftshader",
      "--use-vulkan=swiftshader",
      "--enable-unsafe-swiftshader",
      "--ozone-platform=x11",
      "--disable-vulkan-surface",
      "--disable-gpu-sandbox",
      // One picture takes the processor so long that Chrome believes the drawing hangs, and ends it.
      "--disable-gpu-watchdog",
    ]
  : ["--use-angle=vulkan"];

export const launchOptions = {
  executablePath: [
    process.env.CHROMIUM_EXECUTABLE_PATH,
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
  ].find((path) => path && existsSync(path)),
  headless: process.env.OPEN_BEVY_HEADED !== "1",
  args: [
    "--enable-unsafe-webgpu",
    "--ignore-gpu-blocklist",
    "--enable-features=Vulkan,UseSkiaRenderer,WebGPU",
    ...drawing,
    // Two games run side by side, and neither is in the background.
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
  ],
};

// Where the controls are. A test in src/ui/menu/tests.rs compares this with the game.
const SCREENS = {
  desk: {
    options: { viewport: { width: 1280, height: 720 } },
    places: {
      Skirmish: [270, 354],
      Online: [270, 420],
      Start: [1186, 64],
      Ready: [1186, 64],
      "Create room": [142, 640],
      Join: [1050, 389],
      Continue: [270, 258],
      Begin: [639, 178],
      "First room": [420, 170],
      "Copy link": [1030, 64],
      Leave: [64, 64],
      Surrender: [640, 400],
      Yes: [484, 400],
      "Back to the room": [302, 472],
    },
  },
  phone: {
    options: { viewport: { width: 844, height: 390 }, hasTouch: true, isMobile: true },
    places: {
      Skirmish: [402, 190],
      Start: [787, 32],
      Begin: [422, 150],
    },
  },
};

// Pixels for one point of the page: 1 on an old screen, 2 or 3 on a sharp one.
const deviceScaleFactor = Number(process.env.OPEN_BEVY_PIXEL_RATIO ?? 1);

export const optionsOf = (kind) => ({ ...SCREENS[kind].options, deviceScaleFactor });

export class Game {
  problems = [];

  constructor(page, kind) {
    this.page = page;
    this.places = SCREENS[kind].places;
    this.byTouch = Boolean(SCREENS[kind].options.hasTouch);
    page.on("pageerror", (error) => this.problems.push(String(error)));
    page.on("requestfailed", (request) => {
      if (!this.isLeaving) this.problems.push(`${request.url()}: ${request.failure()?.errorText}`);
    });
    page.on("console", (message) => {
      if (message.type() === "error") this.problems.push(message.text());
    });
  }

  // `service` is the place where rooms are listed, if it is not the public one. `link` leads to a room.
  static async open(context, kind, service, link) {
    const game = new Game(context.pages()[0] ?? await context.newPage(), kind);
    const url = new URL(link ?? gameUrl);
    if (service) url.searchParams.set("service", service);
    await game.page.goto(url.href, { waitUntil: "domcontentloaded", timeout: 60_000 });
    return game.start(link ? "OnlineLobby" : "MainMenu");
  }

  // Closes the page in the middle of whatever is going on, and comes back.
  async comeBack() {
    this.isLeaving = true;
    await this.page.reload({ waitUntil: "domcontentloaded", timeout: 60_000 });
    this.isLeaving = false;
    return this.start("MainMenu");
  }

  // From the page to the first screen of the game.
  async start(first) {
    for (let attempt = 1; ; attempt += 1) {
      await this.page.locator("#start").click();
      const marks = await this.until((marks) =>
        marks.appScreen === first || ["error", "unsupported", "silent"].includes(marks.phase));
      if (marks.appScreen === first) return this;
      // Without a graphics card Chrome sometimes finds no adapter at the first question.
      if (marks.phase !== "unsupported" || attempt === 3) throw new Error(`No start: ${marks.phase}`);
    }
  }

  // What the game and the page say about themselves: `appScreen`, `match`, `room`, `phase` …
  marks() {
    return this.page.evaluate(() => ({
      ...document.querySelector("#bevy-canvas").dataset,
      ...document.querySelector("#loading").dataset,
    }));
  }

  async until(isReached, milliseconds = patience) {
    const end = Date.now() + milliseconds;
    for (;;) {
      const marks = await this.marks();
      if (isReached(marks)) return marks;
      const crash = this.problems.find((problem) => problem.includes("panicked at"));
      if (crash) throw new Error(`The game has crashed: ${crash}`);
      if (Date.now() > end) throw new Error(`Stuck at ${JSON.stringify(marks)}: ${isReached}`);
      await this.page.waitForTimeout(250);
    }
  }

  async press(name) {
    const [x, y] = this.places[name];
    // The game has to see the finger or the button go down before it goes up again.
    if (!this.byTouch) return this.page.mouse.click(x, y, { delay: 200 });
    const session = await this.page.context().newCDPSession(this.page);
    await session.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
    await this.page.waitForTimeout(200);
    await session.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await session.detach();
  }

  // Presses a control until the game is where it leads.
  async goes(name, isThere) {
    const end = Date.now() + patience;
    for (;;) {
      await this.press(name);
      try {
        return await this.until(isThere, 8_000);
      } catch (error) {
        if (Date.now() > end) throw new Error(`"${name}" leads nowhere. ${error.message}`);
      }
    }
  }

  // Agrees to the download that the page asks for before the first battle.
  async download() {
    await this.page.locator("#downloads-confirm:enabled").click({ timeout: patience });
    await this.page.locator("#downloads-dialog").waitFor({ state: "hidden", timeout: patience });
  }

  // Waits until the clock of the match shows so many seconds. After a long wait and out of a save
  // the player has to begin.
  async plays(seconds) {
    const waits = (marks) => marks.pause === "BeforeTheStart";
    const runs = (marks) => {
      const [phase, clock] = (marks.match ?? "").split(" ");
      return marks.appScreen === "InMatch" && phase === "Running" && Number(clock) >= seconds;
    };
    if (waits(await this.until((marks) => waits(marks) || runs(marks)))) {
      await this.goes("Begin", (marks) => !waits(marks));
    }
    return this.until(runs);
  }

  // Pictures a second, as the browser asks for them.
  speed(seconds = 5) {
    return this.page.evaluate((seconds) => new Promise((resolve) => {
      const begin = performance.now();
      let count = 0;
      const next = () => {
        count += 1;
        const passed = (performance.now() - begin) / 1000;
        if (passed < seconds) requestAnimationFrame(next);
        else resolve(Math.round(count / passed));
      };
      requestAnimationFrame(next);
    }), seconds);
  }

  frame(name) {
    mkdirSync(output, { recursive: true });
    return captureVisibleFrame(this.page, `${output}/${name}.png`, patience);
  }
}

export function report(name, result) {
  mkdirSync(output, { recursive: true });
  const text = JSON.stringify(result, null, 2);
  writeFileSync(`${output}/${name}.json`, `${text}\n`);
  console.log(text);
}
