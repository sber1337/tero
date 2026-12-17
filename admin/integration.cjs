const { Client } = require("pg"),
  { TOTP, Secret } = require("otpauth"),
  { createHmac, randomBytes, createHash } = require("crypto"),
  { spawn } = require("child_process"),
  assert = require("node:assert/strict"),
  ws = require("ws");
const rand = () => randomBytes(32).toString("base64url"),
  hash = (v) => createHash("sha256").update(v).digest("base64url");
const name = "test_" + randomBytes(8).toString("hex"),
  conn =
    "postgres://tero" +
    (process.env.TERO_TEST_DB_PASSWORD
      ? ":" + encodeURIComponent(process.env.TERO_TEST_DB_PASSWORD)
      : "") +
    "@127.0.0.1:55391/",
  pg = new Client({ connectionString: conn + "postgres" }),
  env = {
    ...process.env,
    DATABASE_URL: conn + name,
    TERO_MASTER: rand(),
    TERO_BOOTSTRAP: rand(),
  };
assert(process.env.TERO_TEST_PORTS, "Run through tests/loopback.py");
delete env.TERO_CLICKHOUSE;
if (process.env.TERO_TEST_CLICKHOUSE) {
  assert.match(process.env.TERO_TEST_CLICKHOUSE, /^http:\/\/127\.0\.0\.1:\d+$/);
  env.TERO_CLICKHOUSE = process.env.TERO_TEST_CLICKHOUSE;
}
delete env.TERO_NATS;
delete env.TERO_POLICY_FILE;
if (process.env.TERO_TEST_NATS) {
  env.TERO_NATS =
    "nats://worker:" + process.env.TERO_TEST_NATS_PASS + "@127.0.0.1:58422";
  env.TERO_WORKERS = "4";
}
let unavailable = false;
const updates = [],
  messages = [],
  answers = [];
let updateId = 0;
let rejectSendAt = -1;
let staleCallback;
let rejectNextPoll = false;
const botCommand = (text, id = 123, type = "private", language_code = "ru") =>
  updates.push({
    update_id: ++updateId,
    message: { text, from: { id, language_code }, chat: { type, id } },
  });
const bot = require("node:http").createServer(async (req, res) => {
  const chunks = [];
  for await (const part of req) chunks.push(part);
  const data = JSON.parse(Buffer.concat(chunks).toString());
  const method = req.url.split("/").pop();
  if (method === "getUpdates" && rejectNextPoll) {
    rejectNextPoll = false;
    res.writeHead(503);
    res.end();
    return;
  }
  if (method === "sendMessage") {
    messages.push(data);
    const buttons = data.reply_markup?.inline_keyboard.flat() ?? [];
    if (
      messages.length === rejectSendAt ||
      buttons.some((b) => Buffer.byteLength(b.callback_data ?? "") > 64)
    ) {
      res.writeHead(403, { "content-type": "application/json" });
      res.end(JSON.stringify({ ok: false }));
      return;
    }
  }
  if (method === "answerCallbackQuery") {
    answers.push(data);
    if (data.callback_query_id === staleCallback) {
      res.writeHead(400, { "content-type": "application/json" });
      res.end(JSON.stringify({ ok: false }));
      return;
    }
  }
  res.writeHead(200, { "content-type": "application/json" });
  res.end(
    JSON.stringify({
      ok: true,
      result:
        method === "getUpdates"
          ? updates.filter((u) => u.update_id >= data.offset)
          : true,
    }),
  );
});
const ai = require("node:http").createServer(async (req, res) => {
  const request = [];
  for await (const part of req) request.push(part);
  const action = Buffer.concat(request)
    .toString()
    .includes("Candidate action: start")
    ? "start"
    : "restart";
  if (unavailable) {
    res.writeHead(503);
    res.end();
    return;
  }
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  res.end(
    "data: " +
      JSON.stringify({
        choices: [{ delta: { content: action + "\nFixture offline" } }],
      }) +
      "\n\ndata: [DONE]\n\n",
  );
});
let child,
  db,
  created = false;
const sleep = (n) => new Promise((r) => setTimeout(r, n));
async function until(fn, label) {
  for (let i = 0; i < 80; i++) {
    if (await fn()) return;
    await sleep(200);
  }
  throw Error("Timeout: " + label);
}
const screens = [
  [320, 568],
  [390, 844],
  [640, 360],
  [667, 375],
  [768, 1024],
  [1024, 768],
  [1280, 720],
  [2102, 1017],
  [2560, 1440],
];
async function capture(page, label) {
  const file = process.env.TERO_TEST_SCREEN;
  if (file)
    await page.screenshot({ path: file.replace(/\.png$/, `-${label}.png`) });
}
async function waitForMapResize(page) {
  // ResizeObserver runs between animation frames. The backing buffer may use
  // fractional scale or cap its pixel count independently of the CSS viewport.
  await page.evaluate(
    () =>
      new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(resolve)),
      ),
  );
}
async function checkMapSeams(page) {
  // Sample the land layer in 16:9 windows, independent of flight positions.
  // A date-line jump fills these two oceans and cuts a gap across Siberia.
  await waitForMapResize(page);
  const land = await page
    .locator(".signal-map canvas")
    .first()
    .evaluate((canvas) => {
      const ctx = canvas.getContext("2d");
      const scale = canvas.width / 1280;
      const visible = (x, y, w, h) =>
        ctx
          .getImageData(x * scale, y * scale, w * scale, h * scale)
          .data.some((value, i) => i % 4 === 3 && value >= 100);
      return {
        norwegianSea: visible(602, 176, 27, 24),
        southPacific: visible(135, 515, 125, 25),
        siberia: visible(989, 185, 68, 11),
      };
    });
  assert.deepEqual(land, {
    norwegianSea: false,
    southPacific: false,
    siberia: true,
  });
}
async function checkLoginLayout(page, setup, sizes = screens) {
  await page.locator(setup ? ".setup-help" : "input[name=key]").waitFor();
  for (const lang of ["ru", "en"]) {
    assert.equal(
      await page.locator(".login input[name=key]").count(),
      setup ? 0 : 1,
    );
    assert.equal(await page.locator(".login input[name=code]").count(), 0);
    assert.equal(await page.locator(".login .signal-map canvas").count(), 2);
    assert.equal(
      await page.locator(".login h2").innerText(),
      lang === "ru" ? "Вход" : "Sign in",
    );
    for (const [width, height] of sizes) {
      await page.setViewportSize({ width, height });
      const view = await page.evaluate(() => {
        const brand = document
          .querySelector(".login .brand")
          .getBoundingClientRect();
        const toggle = document
          .querySelector(".login header button")
          .getBoundingClientRect();
        const card = document
          .querySelector(".login article")
          .getBoundingClientRect();
        const root = document.documentElement;
        return {
          overflow: root.scrollWidth > root.clientWidth,
          scroll: root.scrollHeight > root.clientHeight,
          header:
            brand.left <= Math.max(20, root.clientWidth * 0.05) &&
            brand.right < toggle.left &&
            toggle.right >
              root.clientWidth - Math.max(20, root.clientWidth * 0.05) &&
            Math.max(toggle.bottom, brand.bottom) <= card.top,
          top: card.top + scrollY,
          bottom: root.scrollHeight - (card.bottom + scrollY),
          width: card.width,
          heading: parseFloat(
            getComputedStyle(document.querySelector(".login h2")).fontSize,
          ),
          center: (card.left + card.right - root.clientWidth) / 2,
        };
      });
      const context = `${lang} ${setup ? "setup" : "login"} ${width}×${height}`;
      assert(!view.overflow && view.top >= 0 && view.bottom >= 0, context);
      assert(view.header && Math.abs(view.center) < 1, context);
      if (height >= 720) assert(Math.abs(view.top - view.bottom) < 2, context);
      if (setup && [390, 1280].includes(width))
        await capture(page, `setup-${lang}-${width}`);
      if (!setup) {
        assert(!view.scroll, context);
        if (width >= 1024)
          assert(view.width <= 440 && view.heading <= 28, context);
        if (lang === "ru" && (width === 1280 || width === 2560))
          await checkMapSeams(page);
        if ([320, 390, 640, 667, 1280, 2102, 2560].includes(width)) {
          const scale = await page.evaluate(() => devicePixelRatio);
          await capture(
            page,
            `login-${lang}-${width}${scale === 1 ? "" : `@${scale}x`}`,
          );
        }
      }
    }
    await page.locator(".login .line button").click();
  }
}

async function createOwner(browser, addr, setup) {
  const url = new URL("/", addr).href;
  const page = await browser.newPage({ locale: "ru-RU" });
  page.setDefaultTimeout(5000);
  await page.route(addr + "setup", (route) => route.fulfill({ status: 503 }), {
    times: 1,
  });
  await page.goto(url);
  await page.getByRole("alert").waitFor();
  assert.equal(await page.locator(".login form").count(), 0);
  await page.getByText("Повторить", { exact: true }).click();
  await checkLoginLayout(page, true);

  const phone = await browser.newPage({
    locale: "ru-RU",
    isMobile: true,
    hasTouch: true,
    deviceScaleFactor: 2,
  });
  await phone.goto(url);
  await checkLoginLayout(phone, true, [
    [320, 568],
    [640, 360],
  ]);
  await page.setViewportSize({ width: 1280, height: 800 });
  const owner_key = await setup();
  for (const tab of [page, phone]) {
    await tab.evaluate(() => window.dispatchEvent(new Event("focus")));
    await tab.locator("input[name=key]").waitFor();
    assert.equal(await tab.locator("input[name=code]").count(), 0);
  }
  await phone.close();
  await page.locator("input[name=key]").fill(owner_key);
  const result = page.waitForResponse((r) => r.url() === addr + "login");
  await page.locator(".primary").click();
  const { token } = await (await result).json();
  assert(token);
  await page.locator("section h1").waitFor();
  await page.setViewportSize({ width: 1280, height: 800 });
  assert.match(
    await page.locator(".welcome .catalog-note").innerText(),
    /My Key/,
  );
  await page.locator(".welcome .primary").click();
  assert(await page.locator("input[name=fingerprint]").isVisible());
  for (const [field, value] of Object.entries({
    id: "node",
    name: "Loopback",
    addr: "127.0.0.1",
    port: process.env.TERO_TEST_PORTS.split(",")[0],
    user: "test",
    fingerprint: process.env.TERO_TEST_KEY,
    password: "local-fixture",
  }))
    await page.locator(`input[name=${field}]`).fill(value);
  await page.locator("form .primary").click();
  await page
    .locator(".records")
    .getByText("Loopback", { exact: true })
    .waitFor();
  await page.locator(".links button").first().click();
  assert.equal(await page.locator(".stats strong").first().innerText(), "1");
  assert(await page.locator(".monitoring-off").isVisible());
  await page.locator(".links button").nth(2).click();
  await page.locator(".member-grant summary").first().click();
  assert.match(
    await page.locator(".member-grant p").first().innerText(),
    /владелец/,
  );
  await page.locator("select[name=role]").selectOption("Admin");
  assert.match(await page.locator("#role-help").innerText(), /всеми серверами/);
  assert.equal(await page.locator("input[name=hosts]").count(), 0);
  await page.locator(".links button").nth(12).click();
  const saved = page.waitForEvent("download");
  await page.getByText("Скачать копию", { exact: true }).click();
  const file = await saved;
  const download = await file.path();
  assert(download);
  await page.locator(".backup-actions input").setInputFiles(download);
  await page.setViewportSize({ width: 320, height: 640 });
  const restore = page.getByText("Восстановить", { exact: true });
  await restore.waitFor();
  assert(
    await page
      .locator(".backup-actions")
      .last()
      .evaluate((n) => n.scrollWidth <= n.clientWidth),
  );
  page.once("dialog", (dialog) => dialog.dismiss());
  await restore.click();
  assert(await restore.isVisible());
  page.once("dialog", (dialog) => dialog.accept());
  const restored = page.waitForResponse((r) => r.url() === addr + "restore");
  await restore.click();
  assert.equal((await restored).status(), 200);
  await restore.waitFor({ state: "detached" });
  await file.delete();
  await page.setViewportSize({ width: 1280, height: 800 });
  console.log("Owner backup download, preview, cancel and restore OK");
  await page.getByText("Добавить второй фактор", { exact: true }).click();
  assert((await page.locator(".secret code").innerText()).startsWith("•"));
  await page.locator(".secret .reveal").click();
  const secret = await page.locator(".secret code").innerText();
  const totp = new TOTP({ secret: Secret.fromBase32(secret) });
  const enable = async (code) => {
    const f = page.locator("article").filter({ has: page.locator(".secret") });
    await f.locator("input[name=key]").fill(owner_key);
    await f.locator("input[name=code]").fill(code);
    const enabled = page.waitForResponse(
      (r) => r.url() === addr + "enable-totp",
    );
    await f.locator("button.primary").click();
    return (await enabled).status();
  };
  const wrong = String((Number(totp.generate()) + 1) % 1000000).padStart(
    6,
    "0",
  );
  assert.equal(await enable(wrong), 400);
  const code = totp.generate();
  assert.equal(await enable(code), 200);
  await page.locator(".secret").waitFor({ state: "detached" });
  await page.close();
  return { token, owner_key, code };
}
async function go() {
  await new Promise((r) => ai.listen(0, "127.0.0.1", r));
  await new Promise((r) => bot.listen(0, "127.0.0.1", r));
  env.TERO_TELEGRAM_API = "http://127.0.0.1:" + bot.address().port;
  env.TERO_PUBLIC_URL = "https://vault.example.org";
  await pg.connect();
  await pg.query("CREATE DATABASE " + name);
  created = true;
  db = new Client({ connectionString: conn + name });
  await db.connect();
  // Exercise an in-place upgrade in one profile and a clean install in the other.
  if (env.TERO_NATS) {
    await db.query(`
      CREATE TABLE incidents (
        id text PRIMARY KEY, at bigint NOT NULL, host text NOT NULL, kind text NOT NULL,
        state text NOT NULL, service text NOT NULL DEFAULT '', action text NOT NULL DEFAULT '',
        revision text NOT NULL DEFAULT '', expires bigint NOT NULL DEFAULT 0,
        report text NOT NULL DEFAULT '', approver text NOT NULL DEFAULT ''
      );
      INSERT INTO incidents(id,at,host,kind,state,expires)
        SELECT 'prior-'||s, extract(epoch from now())::bigint, 'prior', 'stopped demo',
               s, extract(epoch from now())::bigint + 300
        FROM unnest(ARRAY['running','diagnosing','pending','resolved']) AS s;
    `);
  }
  const reserved = require("node:net").createServer();
  await new Promise((resolve) => reserved.listen(0, "127.0.0.1", resolve));
  const port = reserved.address().port;
  await new Promise((resolve) => reserved.close(resolve));
  env.TERO_LISTEN = "127.0.0.1:" + port;
  child = spawn(process.argv[2] || "target/debug/tero-server.exe", [], {
    env,
    stdio: "inherit",
    windowsHide: true,
  });
  const addr = "http://" + env.TERO_LISTEN + "/api/v1/";
  for (let i = 0; i < 80; i++) {
    assert.equal(child.exitCode, null, "Server exited before becoming ready");
    if (await fetch(addr + "health").catch(() => false)) break;
    await sleep(100);
  }
  if (env.TERO_NATS) {
    const migrated = await db.query(
      "SELECT state,telegram_ref FROM incidents WHERE host='prior' ORDER BY id",
    );
    assert.deepEqual(
      migrated.rows.map((r) => r.state),
      ["manual", "pending", "resolved", "manual"],
    );
    assert(migrated.rows.every((r) => r.telegram_ref === null));
    await db.query("DELETE FROM incidents WHERE host='prior'");
    console.log(
      "Upgrade preserves pending and resolved incidents and stops interrupted runs OK",
    );
  }
  if (env.TERO_DB_CA) {
    const ssl = await db.query(
      "SELECT count(*) FROM pg_stat_ssl s JOIN pg_stat_activity a USING(pid) WHERE a.datname=current_database() AND s.ssl",
    );
    assert.ok(+ssl.rows[0].count > 0, "Expected TLS to the database");
    console.log("PostgreSQL TLS verified");
  }
  let token = "";
  async function post(
    op,
    body = {},
    key = token,
    code = 200,
    device = "test",
    extra = {},
  ) {
    let r = await fetch(addr + op, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: "Bearer " + key,
        "X-Tero-Device": device,
        ...extra,
      },
      body: JSON.stringify(body),
    });
    assert.equal(r.status, code, op + " " + r.status);
    if (r.ok) return r.json();
  }
  async function checkStatus(required) {
    const response = await fetch(addr + "setup");
    assert.equal(response.status, 200);
    assert.equal(response.headers.get("cache-control"), "no-store");
    assert.deepEqual(await response.json(), { required });
  }
  await checkStatus(true);
  let owner_key, code, oldSession;
  async function setup() {
    const key = env.TERO_BOOTSTRAP;
    const owner = rand();
    const owner_hash = hash(owner);
    await post("setup", { key: rand(), owner_hash }, "", 401);
    await post("setup", { key, owner_hash: hash(key) }, "", 400);
    await post("login", { key }, "", 401);
    await post("setup", { key, owner_hash }, "");
    await post("setup", { key, owner_hash: hash(rand()) }, "", 409);
    await post("catalog", {}, owner, 401);
    oldSession = (await post("login", { key: owner }, "")).token;
    assert.equal((await post("overview", {}, oldSession)).key_only, true);
    return owner;
  }
  if (process.env.TERO_TEST_CHROME) {
    const { chromium } = require("../landing/node_modules/playwright");
    const browser = await chromium.launch({
      executablePath: process.env.TERO_TEST_CHROME,
      headless: true,
    });
    try {
      ({ token, owner_key, code } = await createOwner(browser, addr, setup));
    } finally {
      await browser.close();
    }
  } else {
    owner_key = await setup();
    token = (await post("login", { key: owner_key }, "")).token;
    const secret = new Secret({ size: 20 });
    code = new TOTP({ secret }).generate();
    await post("enable-totp", { key: owner_key, secret: secret.base32, code });
  }
  await checkStatus(false);
  await post("catalog", {}, oldSession, 401);
  await post("login", { key: owner_key }, "", 428);
  await post("login", { key: owner_key, code }, "", 401);
  await post("catalog", {}, owner_key, 401);
  assert.equal((await post("overview")).key_only, false);
  const optional = await post("key", {
    name: "Optional",
    grant: { role: "Admin" },
    key_only: true,
  });
  assert.equal(optional.secret, "");
  await post("catalog", {}, optional.key, 401);
  const optionalSession = await post("login", { key: optional.key }, "");
  await post("overview", {}, optionalSession.token);
  await post("backup", {}, optionalSession.token, 400);
  await post("restore", { file: "invalid" }, optionalSession.token, 400);
  await post("revoke", { id: optional.id });
  await post("overview", {}, optionalSession.token, 401);
  console.log(
    "Desktop setup, key-only login, TOTP enrollment, session invalidation and replay OK",
  );
  let browserKey;
  if (process.env.TERO_TEST_CHROME) {
    const { chromium } = require("../landing/node_modules/playwright");
    const browser = await chromium.launch({
      executablePath: process.env.TERO_TEST_CHROME,
      headless: true,
    });
    try {
      const r = await post("key", {
        name: "Web",
        grant: { role: "Admin", devices: 1 },
      });
      const phone = await browser.newPage({
        locale: "ru-RU",
        isMobile: true,
        hasTouch: true,
        deviceScaleFactor: 2,
      });
      await phone.goto(new URL("/", addr).href);
      await checkLoginLayout(phone, false, [
        [320, 568],
        [640, 360],
      ]);
      await phone.close();
      const page = await browser.newPage({ locale: "ru-RU" });
      page.setDefaultTimeout(5000);
      const errors = [];
      page.on("pageerror", (err) => errors.push(err.message));
      await page.route(
        addr + "setup",
        (route) => route.fulfill({ status: 405 }),
        { times: 1 },
      );
      await page.goto(new URL("/", addr).href);
      await page.locator("input[name=key]").waitFor();
      await page.reload();
      await checkLoginLayout(page, false);
      let loginRequests = 0;
      const countLogin = (req) => {
        if (req.url() === addr + "login") loginRequests++;
      };
      page.on("request", countLogin);
      for (const prefix of ["my.", "recovery."]) {
        const key = page.locator("input[name=key]");
        await key.fill(" " + prefix + rand());
        await key.press("Enter");
        assert(await page.locator(".login button.primary").isDisabled());
        assert.match(
          await page.getByRole("alert").innerText(),
          /синхронизации/,
        );
        await key.fill("");
      }
      page.off("request", countLogin);
      assert.equal(loginRequests, 0);
      await page.setViewportSize({ width: 1280, height: 720 });
      await waitForMapResize(page);
      await capture(page, "login");
      await page.emulateMedia({ reducedMotion: "reduce" });
      await page.mouse.move(381, 319);
      const tip = page.locator(".signal-map span");
      await tip.waitFor();
      assert.equal(await tip.innerText(), "Нью-Йорк");
      const label = await tip.boundingBox();
      const card = await page.locator(".login article").boundingBox();
      assert(label.x + label.width < card.x);
      const map = page.locator(".signal-map canvas").last();
      const frame = await map.evaluate((canvas) => canvas.toDataURL());
      await page.mouse.click(381, 319);
      await page.waitForTimeout(100);
      assert(
        (await map.evaluate((canvas) => canvas.toDataURL())) === frame,
        "Motion is disabled",
      );
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.mouse.move(40, 100);
      await tip.waitFor({ state: "hidden" });
      await page.locator("input[name=key]").fill(r.key);
      await page.locator(".primary").click();
      await page
        .locator("input[name=code]")
        .fill(new TOTP({ secret: Secret.fromBase32(r.secret) }).generate());
      await page.locator(".primary").click();
      await page.locator("section h1").waitFor();
      if (process.env.TERO_TEST_SCREEN)
        await page.screenshot({ path: process.env.TERO_TEST_SCREEN });
      for (const lang of ["ru", "en"]) {
        const items = page.locator(".links button");
        assert.equal(await items.count(), 13);
        const toggle = page.locator(".nav-toggle");
        await page.setViewportSize({ width: 390, height: 844 });
        await toggle.click();
        await capture(page, `sections-${lang}`);
        await toggle.press("Escape");
        assert(await items.first().isHidden());
        for (let i = 0; i < 13; i++) {
          await page.setViewportSize({ width: 320, height: 568 });
          await toggle.click();
          const title = await items.nth(i).innerText();
          await items.nth(i).click();
          assert(await items.nth(i).isHidden());
          assert.equal(await page.locator("section h1").innerText(), title);
          if (i === 2) {
            const role = page.locator("select[name=role]");
            assert.equal(await role.locator("option[value=Admin]").count(), 0);
            assert.equal(await role.inputValue(), "Viewer");
            assert.match(
              await page.locator("#role-help").innerText(),
              lang === "ru" ? /журналы/ : /logs/,
            );
            await role.selectOption("Operator");
            assert.match(await page.locator("#role-help").innerText(), /SSH/);
            await role.selectOption("Custom");
            assert.equal(await page.locator(".grant-options input").count(), 8);
            await page.locator("input[name=ai]").check();
            await role.selectOption("Personal");
            assert.equal(
              await page
                .locator(
                  ".grant-options input, input[name=hosts], input[name=groups]",
                )
                .count(),
              0,
            );
            await role.selectOption("Custom");
            assert(!(await page.locator("input[name=ai]").isChecked()));
            await page.locator(".role-help summary").click();
            assert.equal(await page.locator(".role-help dt").count(), 6);
          }
          if (i === 7) {
            const provider = page.locator("select[name=provider]");
            const model = page.locator("select[name=model]");
            await provider.selectOption("Anthropic");
            assert.equal(
              await page.locator("input[name=url]").inputValue(),
              "https://api.anthropic.com/v1",
            );
            assert((await model.locator("option").count()) > 2);
            await model.selectOption("");
            await page.locator("input[name=model]").fill("private-model");
            await page.locator("input[name=key]").fill("fixture");
            await provider.selectOption("OpenAI");
            assert.equal(
              await page.locator("input[name=key]").inputValue(),
              "",
            );
            await model.selectOption("gpt-4.1-mini");
            assert.equal(await model.inputValue(), "gpt-4.1-mini");
          }
          if (i === 10) {
            const panel = page.locator(".telegram-panel");
            if (lang === "ru") {
              await panel.locator("input[name=token]").fill("123:" + rand());
              await panel.locator("button.primary").click();
              await panel.locator(".pair-time").waitFor();
              assert.equal(await panel.locator("input[name=token]").count(), 0);
              await panel.locator(".reveal").click();
              const text = await panel.locator("code").innerText();
              assert(
                /^\/start [0-9a-f]{32}$/.test(text),
                "pair command missing",
              );
              botCommand(text);
              await panel
                .getByText("Telegram подключён", { exact: true })
                .waitFor({ timeout: 15000 });
              assert.equal(await panel.locator("code").count(), 0);
              assert.equal(await panel.locator("input[name=token]").count(), 0);
              await panel.getByText("Сменить бота").click();
              await panel.getByText("Отмена").click();
              assert.equal(await panel.locator("input[name=token]").count(), 0);
            } else {
              await panel
                .getByText("Telegram connected", { exact: true })
                .waitFor();
            }
          }
          for (const [width, height] of screens) {
            await page.setViewportSize({ width, height });
            const overflow = await page.evaluate(
              () =>
                [
                  document.documentElement,
                  ...document.querySelectorAll("nav, .links, article, .stats"),
                ].some((node) => node.scrollWidth > node.clientWidth) ||
                document.querySelector("section").clientWidth > 1240 ||
                parseFloat(getComputedStyle(document.body).fontSize) > 16,
            );
            assert.equal(
              overflow,
              false,
              `${lang} section ${i} overflows at ${width}px`,
            );
            if (i === 0 && [390, 2102].includes(width))
              await capture(page, `overview-${lang}-${width}`);
            if (i === 2 && width === 390)
              await capture(page, `members-${lang}-${width}`);
            if (i === 7 && width === 390)
              await capture(page, `models-${lang}-${width}`);
          }
        }
        await page
          .getByText(lang === "ru" ? "EN" : "RU", { exact: true })
          .click();
      }
      await page.locator(".links button").nth(2).click();
      await page.locator("input[name=name]").fill("Browser Sync");
      await page.locator("select[name=role]").selectOption("Personal");
      const create = page.waitForResponse((r) => r.url().endsWith("/key"));
      await page.locator("form .primary").click();
      const { id } = await (await create).json();
      const issued = await page.locator(".result pre").innerText();
      const seed = issued.match(/my\.([A-Za-z0-9_-]+)/)?.[1];
      const backup = issued.match(/recovery\.([A-Za-z0-9_-]+)/)?.[1];
      assert(
        seed && backup && seed === hash("my/" + backup),
        "My Key derivation",
      );
      browserKey = { id, seed };
      const done = page.waitForResponse((r) => r.url().endsWith("/logout"));
      await page.getByText("Выйти", { exact: true }).click();
      assert.equal((await done).status(), 200);
      await page.getByRole("heading", { name: "Вход", exact: true }).waitFor();
      assert.equal(await page.locator(".login code").count(), 0);
      assert.deepEqual(errors, []);
      console.log("Web admin, 13 sections in both languages and logout OK");
    } finally {
      await browser.close();
    }
  }
  let key = rand();
  let member = await post("key", {
    name: "Mine",
    auth: key,
    grant: { role: "Personal", devices: 2 },
  });
  const item = { id: rand(), revision: 1, data: rand() };
  await post("records", [item], key);
  assert.deepEqual(await post("records", [], key, 200, "two"), [item]);
  await post("records", [item], key, 409);
  await post("records", [], key, 401, "third");
  await post("records", [{ ...item, revision: 2 }], key);
  await post("revoke", { id: member.id });
  await post("catalog", {}, key, 401);
  console.log("Vault conflict, device cap and revoke OK");
  if (process.env.TERO_TEST_SYNC) {
    const seed = browserKey?.seed ?? hash("my/" + rand());
    const personal =
      browserKey ??
      (await post("key", {
        name: "Sync",
        auth: hash("auth/" + seed),
        grant: { role: "Personal", devices: 2 },
      }));
    const proc = spawn(process.env.TERO_TEST_SYNC, [], {
      env: {
        ...process.env,
        TERO_TEST_API_PORT: String(port),
        TERO_TEST_MY_KEY: "my." + seed,
      },
      windowsHide: true,
      stdio: "inherit",
    });
    assert.equal(
      await new Promise((resolve, reject) => {
        proc.on("error", reject);
        proc.on("exit", resolve);
      }),
      0,
    );
    await post("block", { id: personal.id, device: "one" });
    await post("catalog", {}, hash("auth/" + seed), 401, "one");
    await post("catalog", {}, hash("auth/" + seed), 200, "two");
    console.log(
      "Two Rust Vault clients, encrypted records, offline merge and device removal OK",
    );
  }
  const ssh = {
    addr: "127.0.0.1",
    port: +process.env.TERO_TEST_PORTS.split(",")[0],
    user: "test",
    fingerprint: process.env.TERO_TEST_KEY,
    password: "local-fixture",
  };
  await post("host", {
    id: "node",
    name: "Loopback",
    group: "dev",
    ssh,
    monitor: {},
  });
  const sampleAuth = rand();
  const personalBackup = await post("key", {
    name: "Backup",
    auth: sampleAuth,
    grant: { role: "Personal" },
  });
  const sample = { id: rand(), revision: 1, data: rand() };
  await post("records", [sample], sampleAuth);
  await post("settings", {
    name: "commands",
    value: { Test: "echo restored" },
  });
  const { file } = await post("backup");
  assert(
    !file.includes(ssh.password) &&
      !file.includes(sample.data) &&
      !file.includes("restored"),
  );
  await post("preview", { file: "!!" + file.slice(2) }, token, 400);
  const firstPreview = await post("preview", { file });
  assert.equal(firstPreview.hosts, 1);
  await post("host", {
    id: "node",
    name: "Changed",
    group: "dev",
    ssh,
    monitor: {},
  });
  await post("restore", { file, confirm: firstPreview.proof }, token, 409);
  await post("settings", { name: "commands", value: {} });
  await db.query("DELETE FROM records WHERE member=$1", [personalBackup.id]);
  const check = await post("preview", { file });
  const restored = await post("restore", { file, confirm: check.proof });
  assert.equal(restored.restored, 1);
  assert.deepEqual(await post("records", [], sampleAuth), [sample]);
  assert.equal((await post("catalog")).hosts[0].name, "Loopback");
  assert.equal((await post("catalog")).commands.Test, "echo restored");
  await post("records", [{ ...sample, revision: 2 }], sampleAuth);
  await post("restore", {
    file,
    confirm: (await post("preview", { file })).proof,
  });
  assert.equal((await post("records", [], sampleAuth))[0].revision, 2);
  await post("revoke", { id: personalBackup.id });
  await post("restore", {
    file,
    confirm: (await post("preview", { file })).proof,
  });
  await post("records", [], sampleAuth, 401);
  console.log(
    "Encrypted catalog, stale preview, owner access, restored records and revocation OK",
  );
  let op = await post("key", {
      name: "Ops",
      grant: { role: "Operator", groups: ["dev"] },
    }),
    viewer = await post("key", {
      name: "Watch",
      grant: { role: "Viewer", hosts: ["node"] },
    });
  assert.equal((await post("catalog", {}, op.key)).hosts.length, 1);
  const unrelated = await post("key", {
    name: "No access",
    grant: { role: "Operator", groups: ["other"] },
  });
  assert.equal((await post("catalog", {}, unrelated.key)).hosts.length, 0);
  await post("logs", { hosts: ["node"] }, unrelated.key, 400);
  await post("overview", {}, op.key, 400);
  for (const [operation, right, value] of [
    ["metrics", "monitor", ""],
    ["logs", "logs", "journal"],
    ["exec", "ssh", "true"],
  ]) {
    for (const rights of [["ai"], [right], ["ai", right]]) {
      const actor = await post("key", {
        name: operation,
        grant: { role: "Custom", hosts: ["node"], rights },
      });
      const allowed = rights.length === 2;
      const result = await post(
        "agent",
        { host: "node", action: { operation, value } },
        actor.key,
        allowed ? 200 : 400,
      );
      if (allowed) assert.equal(result.output.trim(), "ok");
    }
  }
  console.log("Agent requires ai and the matching host permission OK");

  const changes = new ws(addr.replace("http", "ws") + "changes", {
    headers: {
      authorization: "Bearer " + viewer.key,
      "x-tero-device": "monitor",
    },
  });
  try {
    await until(() => changes.readyState === ws.OPEN, "Open changes WebSocket");
    await post("block", { id: viewer.id, device: "monitor" });
    // The device must be disconnected without waiting for the 15 s heartbeat.
    for (let i = 0; i < 40 && changes.readyState !== ws.CLOSED; i++)
      await sleep(50);
    assert.equal(changes.readyState, ws.CLOSED);
    await post("catalog", {}, viewer.key, 401, "monitor");
    await post("catalog", {}, viewer.key, 200, "other");
  } finally {
    changes.close();
  }
  console.log("Device block closes changes WS and preserves another device OK");
  const hook = rand();
  await post("settings", { name: "webhook", value: hook });
  const event = {
    event: rand().replace(/^-/, "a"),
    at: Math.floor(Date.now() / 1000),
    host: "node",
    kind: "offline",
  };
  const signed = async (e, code = 200) =>
    post("hook", e, "", code, "test", {
      "x-tero-signature": createHmac("sha256", hook)
        .update(JSON.stringify(e))
        .digest("hex"),
    });
  await signed({ ...event, at: event.at - 600 }, 401);
  await post("hook", event, "", 401);
  for (let i = 0; i < 2; i++)
    await post("hook", event, "", 200, "test", {
      "x-tero-signature": createHmac("sha256", hook)
        .update(JSON.stringify(event))
        .digest("hex"),
    });
  assert.equal((await post("overview")).incidents.length, 1);
  console.log("Host filtering and webhook deduplication OK");
  function socket(room, k, host = "node") {
    let sock = new ws(addr.replace("http", "ws") + "ws/" + host + "/" + room, {
      headers: { authorization: "Bearer " + k, "x-tero-device": "test" },
    });
    sock.frames = [];
    sock.on("message", (d) => sock.frames.push(JSON.parse(d)));
    sock.on("error", (e) => console.error(e.message));
    sock.put = (v) => sock.send(JSON.stringify(v));
    sock.until = async (fn) => {
      for (let i = 0; i < 60; i++) {
        let f = sock.frames.find(fn);
        if (f) return f;
        await sleep(100);
      }
      throw Error("WS timeout " + sock.frames.map((x) => x.type));
    };
    return sock;
  }
  const a = socket("new", op.key);
  let room = (await a.until((f) => f.type === "room")).id;
  a.put({ type: "invite", member: viewer.id, mode: "view", seconds: 30 });
  await sleep(300);
  let b = socket(room, viewer.key);
  await b.until((f) => f.type === "members");
  const output = (s) => (f) =>
    f.type === "output" &&
    Buffer.from(f.data, "base64url").toString().includes(s);
  const input = (sock, text) =>
    sock.put({
      type: "input",
      data: Buffer.from(text + "\r").toString("base64url"),
    });
  input(b, "viewerblocked");
  a.put({ type: "input", data: Buffer.from("hello\r").toString("base64url") });
  await b.until(
    (f) =>
      f.type === "output" &&
      Buffer.from(f.data, "base64url").toString().includes("hello"),
  );
  assert(!a.frames.some(output("viewerblocked")));
  const other = await post("key", {
    name: "Other",
    grant: { role: "Operator", hosts: ["node"] },
  });
  a.put({ type: "invite", member: other.id, mode: "control", seconds: 60 });
  await a.until((f) => f.type === "members" && f.control === other.id);
  const c = socket(room, other.key);
  await c.until(output("hello"));
  input(a, "ownerblocked");
  input(c, "controller");
  await b.until(output("controller"));
  assert(!b.frames.some(output("ownerblocked")));
  a.frames = [];
  a.put({
    type: "invite",
    member: other.id,
    mode: "collaborative",
    seconds: 60,
  });
  await a.until((f) => f.type === "members" && f.control === op.id);
  input(a, "first");
  input(c, "second");
  await b.until(output("first"));
  await b.until(output("second"));
  // Compare decoded PTY bytes across clients, independently of WebSocket framing.
  await Promise.all([a, c].map((client) => client.until(output("second"))));
  const transcript = (client) =>
    Buffer.concat(
      client.frames
        .filter((f) => f.type === "output")
        .map((f) => Buffer.from(f.data, "base64url")),
    ).toString();
  for (const client of [a, b, c]) client.frames = [];
  for (let i = 0; i < 32; i++) input(i % 2 ? a : c, "sync-" + i + "-end");
  await until(
    () =>
      [a, b, c].every(
        (client) => transcript(client).match(/sync-\d+-end/g)?.length === 32,
      ),
    "three PTY readers",
  );
  const shared = transcript(a).match(/sync-\d+-end/g);
  assert.equal(new Set(shared).size, 32);
  for (const client of [b, c])
    assert.deepEqual(transcript(client).match(/sync-\d+-end/g), shared);
  console.log("Three clients received the same 32 inputs in order OK");
  const parallel = socket("new", op.key);
  const secondRoom = (await parallel.until((f) => f.type === "room")).id;
  assert.notEqual(room, secondRoom);
  input(parallel, "separate-session");
  await parallel.until(output("separate-session"));
  assert(!transcript(a).includes("separate-session"));
  parallel.close();
  b.terminate();
  await a.until((f) => f.type === "members" && !f.online.includes(viewer.id));
  input(a, "while-offline");
  await a.until(output("while-offline"));
  b = socket(room, viewer.key);
  await b.until(output("while-offline"));
  input(b, "replayed");
  input(a, "after-resume");
  await b.until(output("after-resume"));
  assert(!transcript(a).includes("replayed"));
  console.log("Independent rooms and guest snapshot after disconnect OK");
  a.put({ type: "kick", member: other.id });
  await until(() => c.readyState === ws.CLOSED, "kick");
  await post("revoke", { id: viewer.id });
  await sleep(3000);
  assert.equal(b.readyState, ws.CLOSED);
  a.close();
  console.log("Shared SSH and revocation OK");
  const localOwner = await post("key", {
    name: "Local",
    grant: { role: "Operator", hosts: ["personal"] },
  });
  const localGuest = await post("key", {
    name: "Local guest",
    grant: { role: "Operator", hosts: ["personal"] },
  });
  const local = socket("new", localOwner.key, "personal");
  const localId = (await local.until((f) => f.type === "room")).id;
  const sendOutput = (text) =>
    local.put({
      type: "output",
      data: Buffer.from(text).toString("base64url"),
    });
  sendOutput("privatehistory");
  local.put({
    type: "invite",
    member: localGuest.id,
    mode: "collaborative",
    seconds: 30,
  });
  sendOutput("sharedscreen");
  await local.until(output("sharedscreen"));
  const guest = socket(localId, localGuest.key, "personal");
  await guest.until(output("sharedscreen"));
  assert(!guest.frames.some(output("privatehistory")));
  input(guest, "reply");
  await local.until(
    (f) =>
      f.type === "input" &&
      Buffer.from(f.data, "base64url").toString().includes("reply"),
  );
  local.close();
  await until(() => guest.readyState === ws.CLOSED, "local owner disconnected");
  console.log(
    "Personal sharing, snapshot privacy, guest input and end of session OK",
  );
  await post("settings", {
    name: "policy",
    value: JSON.stringify({
      version: 1,
      servers: {
        node: {
          diagnostics: true,
          auto_recovery: true,
          services: { "tero-fixture": { allowed_actions: ["restart"] } },
          limits: { max_attempts: 1, cooldown_seconds: 300 },
          on_failure: "audit",
        },
      },
    }),
  });
  await post("settings", {
    name: "ai",
    value: {
      provider: "Custom",
      url: "http://127.0.0.1:" + ai.address().port,
      model: "fixture",
    },
  });
  const probe = process.env.TERO_TEST_HTTP;
  assert.match(probe, /^http:\/\/127\.0\.0\.1:\d+$/);
  const checkHttp = () => fetch(probe, { signal: AbortSignal.timeout(2000) });
  await assert.rejects(checkHttp);
  await post("host", {
    id: "node",
    name: "Loopback",
    group: "dev",
    ssh,
    monitor: { enabled: true, services: ["tero-fixture"], logs: ["journal"] },
  });
  for (let i = 0; i < 60; i++) {
    let { incidents } = await post("overview");
    if (
      incidents.find(
        (r) => r.kind === "stopped tero-fixture" && r.state === "resolved",
      )
    )
      break;
    await sleep(250);
  }
  assert(
    (await post("overview")).incidents.find(
      (r) => r.kind === "stopped tero-fixture" && r.state === "resolved",
    ),
  );
  assert((await post("logs", { hosts: ["node"] }, op.key)).length > 0);
  assert((await post("catalog", {}, op.key)).hosts[0].health.at > 0);
  assert.equal(await (await checkHttp()).text(), "ready");
  console.log(
    "Automated recovery with temporary SSH service, mock AI and archive OK",
  );
  const botAdmin = await post("key", {
    name: "Bot admin",
    grant: { role: "Admin", devices: 1 },
  });
  const botSession = await post(
    "login",
    {
      key: botAdmin.key,
      code: new TOTP({ secret: Secret.fromBase32(botAdmin.secret) }).generate(),
    },
    "",
  );
  updates.length = 0;
  const { pair } = await post(
    "settings",
    {
      name: "telegram",
      value: { token: rand() },
    },
    botSession.token,
  );
  const initialMessages = messages.length;
  rejectNextPoll = true;
  // Telegram rejects the pairing confirmation. The binding must still persist
  // and a later /start must work without resubmitting the one-time code.
  rejectSendAt = initialMessages + 3;
  botCommand("/start");
  botCommand("/start incorrect");
  botCommand("/start " + pair);
  await until(
    async () => (await post("overview")).telegram === 123,
    "Telegram pairing",
  );
  botCommand("/start");
  botCommand("/admin", 456);
  botCommand("/admin", 123, "supergroup");
  botCommand("/admin https://ignored.example.org");
  botCommand("/help", 123, "private", "en");
  await until(
    () => messages.at(-1)?.text?.includes("is connected"),
    "Telegram help",
  );
  const replies = messages.slice(initialMessages);
  assert.equal(rejectNextPoll, false);
  assert.equal(replies.length, 6);
  assert(
    replies.every(
      (m) => m.chat_id === 123 && !JSON.stringify(m).includes(pair),
    ),
  );
  assert.match(replies[0].text, /\/start/);
  assert.match(replies[1].text, /неверный/);
  assert.match(replies[2].text, /\/admin/);
  assert.deepEqual(replies[3], replies[2]);
  assert.equal(
    replies[4].reply_markup.inline_keyboard[0][0].url,
    "https://vault.example.org/",
  );
  console.log(
    "Telegram pairing after send failure, private start, help and admin button RU/EN OK",
  );
  const policy = JSON.parse((await post("overview")).policy);
  policy.servers.node.auto_recovery = false;
  policy.servers.node.on_failure = "telegram";
  const configure = () =>
    post("settings", { name: "policy", value: JSON.stringify(policy) });
  await configure();
  const buttonsByIncident = new Map();
  const trigger = async (id, state = "pending", service = "tero-fixture") => {
    const before = messages.length;
    await signed({
      ...event,
      kind: "stopped " + service,
      event: id,
      at: Math.floor(Date.now() / 1000),
    });
    await until(
      async () =>
        (await post("overview")).incidents.some(
          (r) => r.id === id && r.state === state,
        ),
      id,
    );
    if (state === "pending") {
      const request = () =>
        messages
          .slice(before)
          .find((m) => m.reply_markup?.inline_keyboard?.[0][0].callback_data);
      await until(request, "approval buttons");
      const values = request()
        .reply_markup.inline_keyboard.flat()
        .map((b) => b.callback_data);
      const ref = values[0].slice(4);
      assert.deepEqual(values, ["yes:" + ref, "no:" + ref, "info:" + ref]);
      assert(values.every((value) => Buffer.byteLength(value) <= 64));
      buttonsByIncident.set(id, ref);
    }
  };
  const callback = (key, action, user = 123, languageCode = "ru") =>
    updates.push({
      update_id: ++updateId,
      callback_query: {
        data: action + ":" + (buttonsByIncident.get(key) ?? key),
        from: { id: user, language_code: languageCode },
        id: String(updateId),
      },
    });
  await trigger("approval");
  callback("approval", "yes", 456);
  callback("approval", "info");
  staleCallback = String(updateId);
  callback("approval", "no");
  callback("approval", "yes");
  await until(() => answers.length === 3, "callback replay");
  assert.deepEqual(
    answers.map((x) => x.text),
    [undefined, "OK", "Expired"],
  );
  const state = async (id) =>
    (await post("overview")).incidents.find((r) => r.id === id).state;
  assert.equal(await state("approval"), "denied");
  const receipts = messages.filter((m) =>
    m.text.includes("Вы отклонили восстановление"),
  );
  assert.equal(receipts.length, 1);
  assert.match(receipts[0].text, /node · tero-fixture/);
  assert(!receipts[0].reply_markup);
  assert.equal(
    answers.filter((a) => a.callback_query_id === staleCallback).length,
    1,
  );
  console.log(
    "Rejected callback acknowledgement does not block the next decision OK",
  );
  await trigger("expired");
  await db.query("UPDATE incidents SET expires=0 WHERE id='expired'");
  callback("expired", "yes");
  await until(() => answers.length === 4, "expired approval");
  assert.equal(answers.at(-1).text, "Expired");
  await trigger("deny-en");
  const beforeDenial = messages.length;
  callback("deny-en", "no", 123, "en");
  callback("deny-en", "no", 123, "en");
  await until(() => answers.length === 6, "duplicate denial");
  assert.equal(await state("deny-en"), "denied");
  assert.equal(messages.length, beforeDenial + 1);
  assert.match(messages.at(-1).text, /You declined recovery/);
  assert.equal(answers.at(-1).text, "Expired");
  await trigger("deny-offline");
  rejectSendAt = messages.length + 1;
  callback("deny-offline", "no");
  callback("deny-offline", "yes");
  await until(() => answers.length === 8, "undelivered denial receipt");
  assert.equal(await state("deny-offline"), "denied");
  assert.equal(answers.at(-1).text, "Expired");
  assert.equal(messages.length, rejectSendAt);
  rejectSendAt = -1;
  console.log("RU/EN denial receipts, replay and delivery failure OK");
  await trigger("changed");
  policy.servers.node.services["tero-fixture"].allowed_actions = [];
  await configure();
  callback("changed", "yes");
  await until(
    async () => (await state("changed")) === "manual",
    "policy changed",
  );
  unavailable = true;
  await trigger("unavailable", "manual");
  assert.equal(
    (await post("overview")).audit.filter((r) => r.action === "repair").length,
    1,
  );
  console.log(
    "Telegram pairing, actor checks, replay, expiry, policy changes and model outage OK",
  );
  unavailable = false;
  policy.servers.node.services["tero-broken"] = {
    allowed_actions: ["restart"],
  };
  await configure();
  await trigger("broken", "pending", "tero-broken");
  callback("broken", "yes");
  await until(
    async () => (await state("broken")) === "failed",
    "restart verification",
  );
  policy.servers.node.auto_recovery = true;
  await configure();
  await trigger("cooldown", "manual", "tero-broken");
  assert.equal(
    (await post("overview")).audit.filter((r) => r.action === "repair").length,
    2,
  );
  console.log("One-time approval, failed health check and cooldown OK");
  policy.servers.node.auto_recovery = false;
  policy.servers.node.services["tero-manual"] = {
    allowed_actions: ["restart"],
  };
  await configure();
  const longEvent = "e".repeat(127);
  await trigger(longEvent, "pending", "tero-manual");
  callback(longEvent, "yes");
  callback(longEvent, "yes");
  await until(
    async () => (await state(longEvent)) === "resolved",
    "manual recovery",
  );
  await until(
    () =>
      messages.some(
        (m) => m.text.includes("tero-manual") && m.text.includes("resolved"),
      ),
    "recovery report",
  );
  assert.equal(
    (await post("overview")).audit.filter(
      (r) => r.action === "repair" && r.resource === "node/tero-manual",
    ).length,
    1,
  );
  console.log(
    "Long event, one successful manual recovery, replay and report OK",
  );
  const beforeFailure = messages.length;
  rejectSendAt = beforeFailure + 1;
  await trigger("undelivered", "manual", "tero-broken");
  await until(
    () => messages.length >= beforeFailure + 2,
    "manual review alert",
  );
  assert(messages[beforeFailure].reply_markup);
  assert.match(messages[beforeFailure + 1].text, /Review required/);
  assert(!messages[beforeFailure + 1].reply_markup);
  await trigger("oldbinding", "pending", "tero-broken");
  updates.length = 0;
  const newBot = await post(
    "settings",
    { name: "telegram", value: { token: rand() } },
    botSession.token,
  );
  assert.equal((await post("overview")).telegram, null);
  const beforeRebind = messages.length;
  const oldAnswers = answers.length;
  botCommand("/start " + newBot.pair);
  callback("oldbinding", "info");
  callback("oldbinding", "yes");
  botCommand("/help");
  await until(
    () =>
      answers.length === oldAnswers + 2 && messages.length >= beforeRebind + 2,
    "callbacks after rebind",
  );
  assert.deepEqual(
    answers.slice(oldAnswers).map((a) => a.text),
    ["Expired", "Expired"],
  );
  assert.equal(messages.length, beforeRebind + 2);
  assert.equal(await state("oldbinding"), "pending");
  assert.equal((await post("overview")).telegram, 123);
  console.log(
    "Poll outage, failed alert, manual review and stale buttons after relinking OK",
  );
  await trigger("revokepending", "pending", "tero-broken");
  await post("revoke", { id: botAdmin.id });
  assert.equal((await post("overview")).telegram, null);
  await post("catalog", {}, botSession.token, 401);
  const previousMessages = messages.length;
  botCommand("/admin");
  callback("revokepending", "info");
  callback("revokepending", "yes");
  await trigger("revokedmanual", "manual", "tero-broken");
  await sleep(3300); // Allow a full Telegram polling interval.
  assert.equal(messages.length, previousMessages);
  assert.equal(await state("revokepending"), "pending");
  console.log(
    "Revoked Telegram admin cannot see new reports or approve actions OK",
  );
  if (process.env.TERO_TEST_DOCKER === "1") {
    policy.servers.node.auto_recovery = true;
    policy.servers.node.on_failure = "audit";
    policy.servers.node.containers = {
      "fixture-ok": { allowed_actions: ["start"] },
      "fixture-bad": { allowed_actions: ["start"], stop_if_unhealthy: true },
    };
    await configure();
    await post("host", {
      id: "node",
      name: "Loopback",
      group: "dev",
      ssh,
      monitor: { enabled: true, containers: ["fixture-ok", "fixture-bad"] },
    });
    await db.query("UPDATE checks SET due=0 WHERE host='node'");
    for (let i = 0; i < 100; i++) {
      const { incidents } = await post("overview");
      if (
        incidents.some(
          (r) => r.kind === "container fixture-ok" && r.state === "resolved",
        ) &&
        incidents.some(
          (r) =>
            r.kind === "container fixture-bad" && r.state === "rolled_back",
        )
      )
        break;
      await sleep(350);
    }
    const { incidents, audit } = await post("overview");
    assert(
      incidents.some(
        (r) => r.kind === "container fixture-ok" && r.state === "resolved",
      ),
    );
    assert(
      incidents.some(
        (r) => r.kind === "container fixture-bad" && r.state === "rolled_back",
      ),
    );
    assert.equal(
      audit.filter(
        (r) =>
          r.action === "rollback" && r.resource === "node/docker/fixture-bad",
      ).length,
      1,
    );
    console.log(
      "Ubuntu containers started, checked and unhealthy container rolled back OK",
    );
  }
  const count = Number(process.env.TERO_TEST_LOAD_HOSTS || 0);
  if (count) {
    assert(Number.isInteger(count) && count >= 2 && count <= 250);
    const ports = process.env.TERO_TEST_LOAD_PORTS.split(",").map(Number);
    assert.equal(new Set(ports).size, count);
    const ids = Array.from({ length: count }, (_, i) => "load-" + i);
    const start = performance.now();
    for (let i = 0; i < count; i += 8) {
      await Promise.all(
        ids.slice(i, i + 8).map((id) =>
          post("host", {
            id,
            name: id,
            group: "load",
            ssh: { ...ssh, port: ports[ids.indexOf(id)] },
            monitor: {
              enabled: true,
              http: id === ids[0] ? probe : undefined,
              logs: ids.slice(0, 2).includes(id) ? ["journal"] : [],
            },
          }),
        ),
      );
    }
    const createdMs = Math.round(performance.now() - start);
    const loadReader = await post("key", {
      name: "Load reader",
      grant: { role: "Viewer", groups: ["load"] },
    });
    const snapshots = [];
    for (let i = 0; i < 180; i++) {
      const { hosts } = await post("catalog", {}, loadReader.key);
      assert.equal(hosts.length, count);
      assert(hosts.every((h) => ids.includes(h.id)));
      const ready = hosts.filter(
        (h) => h.health?.at && !h.health.alarms.length,
      );
      if (ready.length === count) break;
      if (i === 179)
        throw Error(
          "Monitoring completed for " + ready.length + " of " + count,
        );
      await sleep(500);
    }
    const readyMs = Math.round(performance.now() - start);
    for (let i = 0; i < 20; i++) {
      const t = performance.now();
      await post("catalog", {}, loadReader.key);
      snapshots.push(performance.now() - t);
    }
    snapshots.sort((x, y) => x - y);
    const two = ids.slice(0, 2);
    const rows = await post(
      "logs",
      { hosts: two, query: "^ok$", regex: true },
      loadReader.key,
    );
    assert.deepEqual(rows.map((row) => row.host).sort(), two);
    await post("logs", { hosts: [...two, "node"] }, loadReader.key, 400);
    assert.equal((await post("catalog", {}, unrelated.key)).hosts.length, 0);
    console.log("Monitoring OK", {
      count,
      createdMs,
      readyMs,
      catalogP95Ms: +snapshots[18].toFixed(2),
    });
    console.log(
      "Cross-host archive and group filtering OK",
      env.TERO_CLICKHOUSE ? "ClickHouse" : "PostgreSQL",
    );
    const minutes = Number(process.env.TERO_TEST_SOAK_MINUTES || 0);
    assert(Number.isInteger(minutes) && minutes >= 0 && minutes <= 4320);
    const previous = new Map();
    let last = performance.now();
    for (let minute = 0; minutes && minute <= minutes; minute++) {
      if (minute) await sleep(60000);
      const { hosts } = await post("catalog", {}, loadReader.key);
      assert.deepEqual(hosts.map((h) => h.id).sort(), [...ids].sort());
      for (const { id, health } of hosts) {
        assert.equal(health.alarms.length, 0, id);
        assert(health.at > (previous.get(id) || 0), "No progress on " + id);
        assert(Date.now() / 1000 - health.at < 100, "Stale sample on " + id);
        previous.set(id, health.at);
      }
      const logs = await post(
        "logs",
        { hosts: two, query: "^ok$", regex: true },
        loadReader.key,
      );
      assert.deepEqual(logs.map((row) => row.host).sort(), two);
      const now = performance.now();
      assert(now - last < 105000, "Interrupted sampling");
      last = now;
      if (minute % 10 === 0 || minute === minutes)
        console.log("Soak OK", { minute, count });
    }
  }
}
go()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(async () => {
    ai.close();
    bot.close();
    if (child) child.kill();
    if (db) await db.end();
    await sleep(400);
    if (created)
      await pg.query("DROP DATABASE IF EXISTS " + name + " WITH (FORCE)");
    await pg.end();
  });
