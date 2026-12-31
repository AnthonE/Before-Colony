import { expect, test, type Page } from "@playwright/test";
import { bc, collectConsole } from "./util";

// Survival in the browser (`scripts/e2e.sh hangar`: a survival server whose fabricator works 60×
// faster, and no drones). The pilot comes in through their bay's airlock, walks to the exchange
// terminal and buys titanium alloy from the colony, looks over the Charter Board and the kitchen,
// makes a combat knife with it at the fabricator, boards at
// the cockpit hatch and launches: thrown out of its bay's door on the ring, it flies home (a dev
// hook's errand) to the dock off the hub's mouth and docks. The walking is the dev hook's (a guide
// walks the pilot's own legs, as an agent's are walked); the terminals' panels are clicked.

const push = (page: Page, cmd: Record<string, unknown>) =>
  page.evaluate((c) => ((window as any).bcInbox ||= []).push(c), cmd);

async function until(
  page: Page,
  what: string,
  pred: (s: Record<string, any>) => boolean,
  ms: number,
): Promise<Record<string, any>> {
  const t0 = Date.now();
  for (;;) {
    const s = await bc(page);
    if (pred(s)) return s;
    if (Date.now() - t0 > ms) throw new Error(`timed out waiting for ${what}: ${JSON.stringify(s)}`);
    await page.waitForTimeout(250);
  }
}

/** Walks to a place in the bay and uses it. */
async function use(page: Page, spot: string) {
  await push(page, { cmd: "walk_to", spot });
  await until(page, `at the ${spot}`, (s) => s.focus === spot && !s.walking_to, 120_000);
  await push(page, { cmd: "use" });
}

test("a pilot works their bay, launches through its doors, and docks home", async ({ page }) => {
  // (Long, and its waits on the game's own state a minute: a page drawing in software, a loaded
  // machine's, takes seconds a frame, and a passing run there took 8.6 minutes of the 10 it had.)
  test.setTimeout(900_000);
  const logs = collectConsole(page);
  await page.goto("/?autoplay=1&name=Tester&quality=low");
  let s = await until(page, "the bay", (s) => s.place === "hangar" && s.seq === "walking", 180_000);
  // The starter kit: a worn Argo in the gantry, and 2,000 credits.
  expect(s.bay).toBe("docked");
  expect(s.bay_line).toBe("argo");
  expect(s.hangar_credits).toBe(2000);
  expect(s.alive).toBe(false);
  // Second-hand inside too: its radiators are tired. A new arrival is told where they are.
  expect(s.bay_faults).toBe(1);
  await expect(page.locator("#news")).toContainText("ARRIVAL", { timeout: 30_000 });
  // On foot: the bay's line (its number, the credits, how fed the pilot is) and a dot to aim by.
  await expect(page.locator("#bay-line")).toBeVisible({ timeout: 30_000 });
  await expect(page.locator("#bay-line")).toHaveText(/^BAY \d\d · [\d,]+ CR · FED$/);
  await expect(page.locator("#dot")).toBeVisible();
  // The way on is marked in the view: the suit's console, to fit the rifle at.
  await until(page, "the suit's console marked", (s) => s.objective === "ARM YOUR SUIT" && s.waypoint === "SUIT MAINTENANCE", 60_000);

  // The exchange: 50 kg of titanium alloy from the colony, at its ask.
  await use(page, "exchange");
  await until(page, "the exchange terminal", (s) => s.terminal === "exchange", 60_000);
  await expect(page.locator("#terminal")).toBeVisible();
  await page.click('[data-act="ex-filter"][data-f="goods"]');
  await page.click('tr[data-item="mat.ti_alloy"]');
  await page.fill('[data-key="qty:mat.ti_alloy"]', "50");
  await page.click('[data-act="trade"][data-side="buy"]');
  await expect(page.locator("#term-log")).toContainText("BOUGHT", { timeout: 30_000 });
  // Their own price instead: the book, and an order that can wait on it.
  await page.click('[data-act="own-price"]');
  await expect(page.locator('[data-key="rest"]')).toHaveCount(1);
  await expect(page.locator('[data-act="order"]')).toHaveCount(1);
  await page.click('[data-act="own-price"]');
  // The Charter Board, a tab away: the colony's contracts and its great works, a contract to post, and
  // the Most Wanted with the pilot's terms.
  await page.click('[data-tab="charter"]');
  await expect(page.locator("#term-body")).toContainText("The colony", { timeout: 30_000 });
  await page.screenshot({ path: "artifacts/charter.png" });
  await page.click('[data-act="board-view"][data-f="works"]');
  await expect(page.locator("#term-body")).toContainText("A SECOND FOUNDRY");
  await expect(page.locator("#term-body")).toContainText("BEFORE COLONY");
  await page.click('[data-act="board-view"][data-f="wanted"]');
  await expect(page.locator('[data-act="ace-terms"]')).toHaveCount(2);
  await page.click('[data-act="board-view"][data-f="post"]');
  await expect(page.locator('[data-act="post"]')).toHaveCount(1);
  // The kitchen: the dishes, and how fed the pilot is.
  await page.click('[data-tab="menu"]');
  await expect(page.locator("#term-body")).toContainText("COOKED BY THE COLONY'S STAFF");
  await expect(page.locator('[data-act="eat"]')).toBeVisible();
  await page.keyboard.press("Escape");
  await until(page, "the terminal closed", (s) => !s.terminal, 60_000);

  // The fabricator: a knife from 60 kg of steel and 20 of titanium alloy.
  await use(page, "fabricator");
  await until(page, "the fabricator", (s) => s.terminal === "fabricator", 60_000);
  await page.click('[data-act="fab-filter"][data-f="weapons"]');
  await page.click('tr[data-item="weapon.combat_knife"]');
  await page.click('[data-act="make"][data-item="weapon.combat_knife"]');
  await expect(page.locator("#term-log")).toContainText("QUEUED", { timeout: 30_000 });
  await expect(page.locator("#term-log")).toContainText("MADE", { timeout: 60_000 });
  await page.click('[data-tab="stores"]');
  await page.click('[data-act="stores-filter"][data-f="weapons"]');
  await expect(page.locator("#term-body")).toContainText(/Knife/);
  await page.keyboard.press("Escape");
  await until(page, "the terminal closed", (s) => !s.terminal, 60_000);

  // The suit's console: overhaul the radiators with components and electronics bought from the
  // colony, fit a G-seat off its shelf, and try a purer propellant. The stat sheet shows what it
  // would launch as.
  await use(page, "exchange");
  await until(page, "the exchange terminal", (s) => s.terminal === "exchange", 60_000);
  for (const [slug, qty] of [["mat.components", "20"], ["mat.electronics", "5"], ["mat.propellant_refined", "10"]]) {
    await page.click('[data-act="ex-filter"][data-f="goods"]');
    await page.click(`tr[data-item="${slug}"]`);
    await page.fill(`[data-key="qty:${slug}"]`, qty);
    await page.click('[data-act="trade"][data-side="buy"]');
    await expect(page.locator("#term-log")).toContainText(/BOUGHT/, { timeout: 30_000 });
  }
  await page.click('[data-act="ex-filter"][data-f="modules"]');
  await page.click('tr[data-item="module.g_seat"]');
  await page.click('[data-act="trade"][data-side="buy"]');
  await expect(page.locator("#term-log")).toContainText(/G-seat/i, { timeout: 30_000 });
  await page.keyboard.press("Escape");
  await until(page, "the terminal closed", (s) => !s.terminal, 60_000);
  await use(page, "suit");
  await until(page, "the suit's console", (s) => s.terminal === "suit", 60_000);
  // It opens on what needs doing first (the beam rifle in their stores, not on the right arm), the
  // suit in its gantry framed in the middle (the page asks the game for the view), a line from each
  // part's tag to the part (the game says where they are). Enter fits it.
  await expect(page.locator("#terminal")).toHaveClass(/refitting/);
  await expect(page.locator(".tag.active")).toContainText("R ARM");
  await expect(page.locator(".nameplate")).toContainText("No beam rifle");
  await expect(page.locator(".leads circle")).toHaveCount(6, { timeout: 30_000 });
  await page.keyboard.press("Enter");
  await expect(page.locator(".nameplate")).toContainText("Ready to launch", { timeout: 30_000 });
  // The torso's tired radiators.
  await page.click('.tag[data-slot="torso"]');
  await page.click('[data-act="overhaul"][data-part="torso"]');
  await expect(page.locator("#term-log")).toContainText("OVERHAULED RADIATORS", { timeout: 30_000 });
  // Equipment: the G-seat is offered on the torso's mount; chosen, the card says what it changes.
  await page.keyboard.press("7");
  await expect(page.locator(".rc.chosen")).toContainText("PILOT BEARS");
  await page.click('[data-act="fit"][data-item="module.g_seat"]');
  s = await until(page, "the G-seat fitted", (s) => s.bay_modules === 1 && s.bay_faults === 0, 30_000);
  // Refined propellant: the standard in the tank is pumped back to the stores, and back again.
  await page.click('.others [data-slot="service"]');
  await page.click('[data-act="refit-pick"][data-key="grade.refined"]');
  await page.click('[data-act="fuel"][data-grade="refined"]');
  await expect(page.locator("#term-log")).toContainText("KG REFINED", { timeout: 30_000 });
  await expect(page.locator('[data-key="grade.refined"]')).toContainText("IN THE TANK");
  await page.click('[data-act="refit-pick"][data-key="grade.standard"]');
  await page.click('[data-act="fuel"][data-grade="standard"]');
  await expect(page.locator("#term-log")).toContainText(/KG STANDARD · 10 KG PUMPED BACK/, { timeout: 30_000 });
  await page.keyboard.press("Escape");
  await until(page, "the terminal closed", (s) => !s.terminal, 60_000);
  const before = (await bc(page)).hangar_credits;
  expect(before).toBeLessThan(2000);

  // Armed, the way on is the cockpit, by its stairs.
  await until(page, "the stairs marked", (s) => String(s.waypoint).startsWith("COCKPIT"), 60_000);
  // Up the stairs to the hatch, and out through the bay doors: the suit rides its bay's cradle
  // in the door on the spinning ring until the catapult fires, and is thrown out of it.
  await page.evaluate(() => {
    const w = window as any;
    w.__hudOverShot = 0;
    setInterval(() => (w.__hudOverShot += w.__bc?.launch_holds && w.__bc?.hud_shown ? 1 : 0), 20);
  });
  await use(page, "cockpit");
  s = await until(page, "the launch", (s) => s.place === "space", 60_000);
  expect(s.bay).toBe("out");
  s = await until(page, "in its bay's cradle", (s) => String(s.surface_body).startsWith("bay:"), 30_000);
  expect(s.surface_body).toBe(`bay:${s.bay_no}`);
  s = await until(page, "flying", (s) => s.seq === "walking" && s.alive, 60_000);
  expect(s.frame).toBe("argo");
  // Flying, the HUD has the corner and the aim: no bay line, no dot.
  await expect(page.locator("#bay-line")).toBeHidden({ timeout: 30_000 });
  await expect(page.locator("#dot")).toBeHidden();
  // The launch shot: outside the ring by the open door, the suit going.
  await page.screenshot({ path: "artifacts/hangar-launch.png" });
  s = await until(page, "thrown out of the door", (s) => s.footing === "free" && s.launch_shots >= 1, 10_000);
  // Out of the middle of it, as drawn: the door and the suit on one clock (they were 8 to 16 m apart).
  // The shot has the view to itself; the HUD comes up as the pilot gets the controls.
  await until(page, "the HUD up after it", (s) => !s.launch_holds && s.hud_shown, 30_000);
  expect(await page.evaluate("window.__hudOverShot")).toBe(0);
  s = await until(page, "the shot drawn", (s) => s.launch_off >= 0, 30_000);
  console.log(`drawn ${Number(s.launch_off).toFixed(2)} m off its place by its door`);
  expect(s.launch_off).toBeLessThan(0.5);
  const [x, y, z] = String(s.pos).split(",").map(Number);
  // Out by the hub's mouth (the bays' doors are 400 m off the colony's axis on the drum's forward
  // face), clear of the dock's approach.
  expect(Math.hypot(y + 4200, z)).toBeGreaterThan(300);
  expect(x).toBeLessThan(-16_900);
  // Out here there's nothing to dock: Enter opens the radio, and asks the dock nothing (no
  // "CAN'T: COME TO REST..." from it). Esc closes the line.
  await page.focus("#bc");
  await page.keyboard.press("Enter");
  await expect(page.locator("#chat-input")).toBeFocused({ timeout: 30_000 });
  await page.keyboard.press("Escape");
  await expect(page.locator("#chat-input")).toBeHidden({ timeout: 30_000 });
  await page.waitForTimeout(1_000);
  await expect(page.locator("#toast")).not.toContainText("COME TO REST");

  // Home: flown to the dock off the hub's mouth, at rest there, Enter takes it in.
  await push(page, { cmd: "fly_to", spot: "dock" });
  const atDock = (s: Record<string, any>) => {
    const [x, y, z] = String(s.pos).split(",").map(Number);
    return Math.hypot(x + 17_700, y + 4_200, z) < 150 && s.speed < 10;
  };
  await until(page, "at rest in the dock", atDock, 360_000);
  await page.focus("#bc");
  await page.keyboard.press("Enter");
  s = await until(page, "home", (s) => s.place === "hangar", 30_000);
  s = await until(page, "on foot again", (s) => s.seq === "walking", 30_000);
  expect(s.bay).toBe("docked");

  // The server agrees.
  const status = await (await page.request.get("/status")).json();
  const mine = status.game.hangars.find((h: any) => h.name === "Tester");
  expect(mine?.place).toBe("hangar");
  expect(mine?.bay).toBe("docked");
  expect(status.game.hot_path_allocations).toBe(0);
  const bad = logs.filter((l) => /\[error\]|\[pageerror\]|%cERROR|panicked/i.test(l));
  if (bad.length) console.log(bad.join("\n"));
  expect(bad).toEqual([]);
});
