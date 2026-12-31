// Opens the built page (or --url) in headless Chromium and plays: tells somebody what to do and sees
// it done, builds a wall, buys furniture, hangs up a picture of its own, comes back to the kept home,
// takes the home's file in again, opens every panel and looks in next door. Saves pictures of it into OUT.
//
//   scripts/build-web.sh && node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2|webgpu]
//     [--kit none]   (the page at URL has no models)
//
// Needs Playwright: `npm install --no-save playwright`, or its path in PLAYWRIGHT. Chromium draws
// with its software renderer: this shows that the page loads, draws and plays, not how fast.
import { createServer } from "node:http";
import { mkdir, readFile } from "node:fs/promises";
import path from "node:path";
import { deflateSync } from "node:zlib";

const { chromium } = await import(process.env.PLAYWRIGHT ?? "playwright");
const [out, ...rest] = process.argv.slice(2);
const option = (name) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : undefined);
if (!out) {
  console.error("usage: node scripts/check-web.mjs OUT [--url URL] [--renderer webgl2|webgpu]");
  process.exit(2);
}
await mkdir(out, { recursive: true });

const root = path.resolve(import.meta.dirname, "../web/dist");
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const server = createServer(async (request, response) => {
  const name = new URL(request.url, "http://localhost").pathname;
  const file = path.join(root, name === "/" ? "index.html" : name);
  const body = file.startsWith(root + path.sep) && (await readFile(file).catch(() => null));
  if (!body) return response.writeHead(404).end();
  response.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" });
  response.end(body);
});
let url = option("--url");
if (!url) {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  url = `http://127.0.0.1:${server.address().port}/`;
}
const kit = option("--kit") !== "none";
const renderer = option("--renderer") ?? "webgl2";
if (renderer) url += `?renderer=${renderer}`;

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 960, height: 540 } });
const problems = [];
page.on("console", (m) => {
  console.log(`[${m.type()}] ${m.text()}`);
  if (m.type() === "error") problems.push(m.text());
});
page.on("pageerror", (error) => {
  if (!String(error).includes("Using exceptions for control flow")) problems.push(String(error));
});
page.on("requestfailed", (request) => problems.push(`failed: ${request.url()}`));
page.on("response", (r) => r.status() >= 400 && problems.push(`${r.status()}: ${r.url()}`));

const state = () => page.evaluate(() => JSON.parse(window.household ?? "null"));
const until = async (what, test, seconds = 120) => {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const now = await state().catch(() => null);
    if (now && test(now)) return now;
    const failed = await page.locator("body[data-failed] #note").textContent({ timeout: 100 }).catch(() => null);
    if (failed) throw new Error(failed);
    if (Date.now() > end) throw new Error(`timed out: ${what}; ${JSON.stringify(now)}`);
    await page.waitForTimeout(250);
  }
};
const picture = (name) => page.screenshot({ path: path.join(out, `${name}.png`), timeout: 120_000 });

/** A PNG of coloured stripes, the player's own picture. */
function stripes(width, height) {
  const table = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (bytes) => (bytes.reduce((c, byte) => table[(c ^ byte) & 255] ^ (c >>> 8), 0xffffffff) ^ 0xffffffff) >>> 0;
  const chunk = (name, data) => {
    const body = Buffer.concat([Buffer.from(name), data]);
    const [long, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    long.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([long, body, sum]);
  };
  const colours = [[214, 92, 60], [240, 190, 90], [60, 120, 118], [244, 232, 208]];
  const rows = Buffer.concat(Array.from({ length: height }, (_, y) =>
    Buffer.from([0, ...Array.from({ length: width }, (_, x) => colours[Math.floor((x + y) / 24) % 4]).flat()])));
  const size = Buffer.alloc(13);
  size.writeUInt32BE(width, 0);
  size.writeUInt32BE(height, 4);
  size.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", size), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

try {
  // Buttons by what they do, as crates/household-client/src/hud.rs calls it.
  const zone = (s, name) => s.zones.find((z) => (name instanceof RegExp ? name.test(z.press) : z.press === name));
  const press = async (name) => {
    const s = await until(`a button ${name}`, (s) => zone(s, name));
    await page.mouse.click(...zone(s, name).at, { delay: 40 });
    return s;
  };
  const corner = async (x, y) => {
    const s = await state();
    const [left, top] = s.tiles[y][x];
    check(`corner ${x}, ${y} of the lot is out of sight at ${left}, ${top}`, left > 0 && left < 960 && top > 0 && top < 540);
    return [left, top];
  };
  const check = (what, holds) => {
    if (!holds) throw new Error(what);
  };

  const start = Date.now();
  await page.goto(url);
  await until("the first frame", (s) => s.people.length > 0);
  console.log(`first frame after ${Date.now() - start} ms`);
  // The kit comes after it, if one is pinned.
  const loaded = await until("the kit", (s) => s.stocked || !kit);
  console.log(`all there after ${Date.now() - start} ms on ${loaded.renderer}, ${loaded.stocked ? "with the kit" : "with plain shapes"}`);
  if (renderer === "webgl2") check(`drawn with ${loaded.renderer}`, /webgl/i.test(loaded.renderer));
  if (zone(loaded, "Help") && loaded.help) await press("Help");
  await picture("home");

  // Somebody new starts with the tutorial: what comes later has no button yet. Then everything at once.
  check("the tutorial does not begin", loaded.begins === 4 && !zone(loaded, "Build") && !zone(loaded, "Street") && !zone(loaded, "Purse"));
  await press("Teach(false)");
  await until("every button", (s) => !s.begins && zone(s, "Build") && zone(s, "Street") && zone(s, "Purse"));

  // Somebody is told to do something and does it: short things first, for work calls at eight.
  const who = loaded.people.find((p) => p.at) ?? loaded.people[0];
  // Pressing the one who is selected already would make the camera follow them.
  if (loaded.selected !== who.id) await press(`Person(PersonId(${who.id}))`);
  await until("the selection", (s) => s.selected === who.id);
  let menu = null;
  for (const kind of ["plant", "basin", "fridge", "sofa", "bookshelf"]) {
    for (const thing of (await state()).objects.filter((o) => o.kind === kind)) {
      await page.mouse.click(...thing.at, { delay: 40 });
      menu = await until("a menu", (s) => s.menu?.some((words) => !/^Go/.test(words)), 8).catch(() => null);
      if (menu) break;
      // Another press puts a menu that is of no use away.
      if ((await state()).menu) await page.mouse.click(...thing.at, { delay: 40 });
    }
    if (menu) break;
  }
  check("nothing offers anything", menu);
  console.log(`${who.name} may: ${menu.menu.join(", ")}`);
  await picture("menu");
  await press(`Choose(${menu.menu.findIndex((words) => !/^Go/.test(words))})`);
  const me = (s) => s.people.find((p) => p.id === who.id);
  const told = await until("the task in the queue", (s) => me(s).queue.some((t) => t.told));
  const task = me(told).queue.find((t) => t.told).what;
  await press("Speed(Fast)");
  await until(`${who.name} at it`, (s) => me(s).queue[0]?.told, 240);
  await picture("told");
  await press("Speed(Faster)");
  await until(`${task} done`, (s) => !me(s).queue.some((t) => t.told), 300);
  console.log(`${who.name} did: ${task}`);

  // A wall, a plant and a picture of the player's own. Time stands still meanwhile.
  await press("Build");
  const before = await until("build mode", (s) => s.building && s.speed === "Paused");
  await press("Shelf(Walls)");
  await press("Tool(Wall)");
  const deep = before.tiles.length - 1;
  // From farther away, to have the whole lot in sight.
  await page.mouse.move(480, 300);
  for (let i = 0; i < 3; i += 1) await page.mouse.wheel(0, 400);
  await until("the whole lot", (s) => s.tiles[deep - 1].every(([, top]) => top < 500), 20);
  // The camera comes to rest slowly, and a corner is only where it was said to be once it has. A frame can take
  // longer than it is until the next look: only another frame that shows the same says that it rests.
  let [last, drawn, still] = ["", -1, 0];
  await until("the camera at rest", (s) => {
    if (s.seconds === drawn) return false;
    const now = JSON.stringify(s.tiles);
    still = now === last ? still + 1 : 0;
    [last, drawn] = [now, s.seconds];
    return still >= 3;
  }, 90);
  await page.mouse.move(...(await corner(4, deep - 1)));
  await page.mouse.down();
  await page.mouse.move(...(await corner(6, deep - 1)), { steps: 3 });
  await page.waitForTimeout(1500);
  await picture("wall");
  await page.mouse.up();
  const walled = await until("the wall", (s) => s.walls === before.walls + 2);
  check("a wall costs", walled.money < before.money);

  // Opens the shelf a piece is on. Going through the shelves can take longer than a wait for what the press brings.
  const seek = async (name) => {
    for (const { press: shelf } of (await state()).zones.filter((z) => /^Shelf\(Group/.test(z.press))) {
      await press(shelf);
      if (await until(name, (s) => zone(s, name), 6).catch(() => null)) return;
    }
    throw new Error(`the catalogue has no ${name}`);
  };
  const find = async (name) => {
    await seek(name);
    return press(name);
  };
  await find(/^Tool\(Piece\(.*"plant"/);
  const [ax, ay] = await corner(9, deep - 1), [bx, by] = await corner(10, deep);
  await page.mouse.move((ax + bx) / 2, (ay + by) / 2);
  await page.waitForTimeout(1000);
  await page.mouse.click((ax + bx) / 2, (ay + by) / 2, { delay: 40 });
  await until("the plant", (s) => s.objects.length === before.objects.length + 1);

  // Taking it up without a picture asks for one.
  await seek(/^Tool\(Piece\(.*"rug.picture"/);
  const chooser = page.waitForEvent("filechooser", { timeout: 60_000 });
  await press(/^Tool\(Piece\(.*"rug.picture"/);
  await (await chooser).setFiles({ name: "stripes.png", mimeType: "image/png", buffer: stripes(320, 240) });
  await until("the picture", (s) => s.pictures === 1);
  const [cx, cy] = await corner(11, deep - 2);
  await page.mouse.move(cx, cy);
  await page.waitForTimeout(1000);
  await page.mouse.click(cx, cy, { delay: 40 });
  const furnished = await until("the rug with it", (s) => s.objects.some((o) => o.kind === "rug.picture"));
  await page.mouse.move(480, 500);
  await picture("built");
  await press("Build");
  await until("time goes on", (s) => !s.building && s.speed !== "Paused");

  // The home as a file, and the home as it was left.
  await press("Files");
  const download = page.waitForEvent("download", { timeout: 60_000 });
  await press("KeepHome");
  const file = await readFile(await (await download).path());
  console.log(`the home's file has ${file.length} bytes`);
  await page.waitForTimeout(500);
  await page.reload();
  // With the kit: its first frame is long, and a file chooser opens only shortly after a click.
  const back = await until("the kept home", (s) => s.people.length > 0 && (s.stocked || !kit));
  check("the home was not kept", back.walls === walled.walls && back.pictures === 1 && back.objects.length === furnished.objects.length && back.step >= before.step);
  await press("Files");
  const opened = page.waitForEvent("filechooser", { timeout: 60_000 });
  await press("OpenHome");
  await (await opened).setFiles({ name: "home.json", mimeType: "application/json", buffer: file });
  const two = await until("the home from the file", (s) => s.homes === back.homes + 1);
  await picture("neighbours");

  // Every panel opens and shows what it is for.
  const opens = async (name, press_, shows) => {
    await press(press_);
    await until(`the ${name}`, (s) => zone(s, shows));
    await page.waitForTimeout(500);
    await picture(name);
  };
  await opens("purse", "Purse", /^Fare\(/);
  await press("Purse");
  // The player lives in the opened home now, whose people are others.
  const now = await state();
  if (!now.people.some((p) => p.id === now.selected)) await press(`Person(PersonId(${now.people[0].id}))`);
  await opens("life", "Life(true)", /^Work\(/);
  await opens("work", /^Work\(/, /^Choose\(/);
  await press("CloseMenu");
  await press("Life(false)");

  // The street: who comes in, whom to ask over, and what it is like next door.
  await opens("street", "Street", /^LookIn\(/);
  await press("Door(Friends)");
  await press(/^AskOver\(/);
  const asks = await until("whom to ask", (s) => s.menu?.length > 0);
  // Its title says how the dinner would be; each guest, what they cost and bring, or why not.
  console.log(`over the street: ${asks.menu.join(", ")}: ${asks.about.join("; ")}`);
  check("nothing says what an evening would be like", /, dinner /.test(asks.about[0]) && asks.about.every((said) => said));
  await picture("ask-over");
  const comes = asks.about.slice(1).findIndex((said) => said.startsWith("$"));
  if (comes >= 0) {
    // The menu lies over the panel it came from: a click reaches it.
    await press(`Choose(${comes})`);
    await until("somebody asked over", (s) => s.notes.some((note) => / will come /.test(note)));
    await picture("asked");
    await press(/^AskOver\(/);
    await until("whom to ask again", (s) => s.menu?.length > 0);
  }
  await press("CloseMenu");
  await until("the menu gone", (s) => !s.menu);
  if (!(await state()).street) await press("Street");
  const here = await state();
  const others = here.neighbours.map((home) => home.id);
  // The opened home is a copy of the first, and is called the same.
  const next = here.neighbours.find((home) => home.name !== "The corner house");
  await press(`LookIn(HouseholdId(${next.id}))`);
  const there = await until("the home next door", (s) => s.at !== here.at && s.people.length > 0);
  console.log(`looked in at ${there.at}`);
  await page.waitForTimeout(1500);
  await picture("next-door");
  const home = (z) => /^LookIn\(/.test(z.press) && !others.some((id) => z.press.includes(`(${id})`));
  const back_home = await until("the way back", (s) => s.zones.some(home));
  await press(back_home.zones.find(home).press);
  await until("one's own home", (s) => s.at === here.at);
  delete two.zones;
  delete two.tiles;
  console.log(JSON.stringify(two));
} catch (error) {
  problems.push(String(error));
  await picture("failed").catch(() => {});
} finally {
  await browser.close();
  server.close();
}
if (problems.length) {
  console.error("problems:\n" + problems.join("\n"));
  process.exit(1);
}
console.log("ok");
