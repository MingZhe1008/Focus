// Usage: node bench/desktop.cjs <efu> <folder with compare.py or memory_speed.py results> [--paced] [--memory]
// This optional Focus-only measurement needs Playwright and Windows WebView2.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");

const file = path.resolve(process.argv[2]);
const out = path.resolve(process.argv[3]);
const target = path.resolve(process.env.FOCUS_DESKTOP_EXE || path.join(__dirname, "..", "dist", "Focus.exe"));
const gap = process.argv.includes("--paced") ? 60 : 0;
const label = gap ? "desktop-paced" : "desktop";
const summary = JSON.parse(fs.readFileSync(path.join(out, "summary.json"), "utf8"));
if (!summary.queries) {
  summary.queries = JSON.parse(execFileSync(process.env.PYTHON || "python",
    ["-B", path.join(__dirname, "desktop_memory.py"), "--queries", path.join(out, "samples.csv")],
    { windowsHide: true, encoding: "utf8" }));
  assert.equal(summary.queries.length, summary.cases);
}
function findPort(dir) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.name === "DevToolsActivePort" && e.isFile()) {
      return Number(fs.readFileSync(p, "utf8").split("\n")[0]);
    }
    if (e.isDirectory() && !e.isSymbolicLink()) {
      const port = findPort(p);
      if (port) return port;
    }
  }
}

async function run() {
  assert(fs.existsSync(file) && fs.existsSync(target));
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "focus-ui-"));
  const app = spawn(target, ["--efu", file], {
    env: { ...process.env, LOCALAPPDATA: home,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0 --no-first-run" },
    windowsHide: true, stdio: "ignore"
  });
  let page, browser;
  try {
    let port;
    for (let i = 0; i < 140 && !port && app.exitCode === null; i++) {
      await delay(150);
      try { port = findPort(home); } catch (_) { /* files may still be opening */ }
    }
    assert(port, "WebView2 did not start in the temporary profile");
    browser = await chromium.connectOverCDP("http://127.0.0.1:" + port, { timeout: 9000 });
    page = browser.contexts()[0].pages()[0] || await browser.contexts()[0].waitForEvent("page");
    page.setDefaultTimeout(15000);
    await page.waitForFunction(n => Number(document.getElementById("total")?.innerText.replace(/\D/g, "")) === n,
                               summary.records, { timeout: 90000 });
    await page.click("#options");
    if (await page.isChecked("#py")) await page.click("#py");
    await page.click("#dismiss");
    await delay(300);
    const rows = await page.evaluate(async ({ queries, gap }) => {
      const rows = [];
      const input = document.querySelector("#searchbox input");
      const latency = document.getElementById("latency");
      for (let round = 0; round <= 3; round++) {
        for (const [index, info] of queries.entries()) {
          if (input.value === info.query) throw new Error("Duplicate adjacent input");
          const result = await new Promise((resolve, reject) => {
            const mo = new MutationObserver(() => {
              if (latency.hidden) return;
              mo.disconnect();
              clearTimeout(timer);
              resolve({ ms: parseFloat(latency.textContent),
                hits: Number(document.getElementById("total").textContent.replace(/\D/g, "")) });
            });
            const timer = setTimeout(() => {
              mo.disconnect(); reject(new Error("Timeout at " + info.query));
            }, 5000);
            mo.observe(latency, { childList: true });
            input.value = info.query;
            input.dispatchEvent(new Event("input", { bubbles: true }));
          });
          if (result.hits !== info.hits) throw new Error("Count differs for " + info.query);
          if (round) rows.push({ round, index, query: info.query, ...result });
          if (gap) await new Promise(done => setTimeout(done, gap));
        }
      }
      return rows;
    }, { queries: summary.queries, gap });
    const durations = rows.map(r => r.ms).sort((a, b) => a - b);
    const n = durations.length;
    const data = {
      version: summary.focus, records: summary.records, sha256: summary.sha256,
      size: await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio]),
      webview: await page.evaluate(() => navigator.userAgent),
      warmup: 1, rounds: 3, attempts: n, pause_after_result_ms: gap,
      p50: (durations[(n - 1) >> 1] + durations[n >> 1]) / 2,
      p95: durations[Math.ceil(n * 0.95) - 1],
      description: "Focus 单端。按用例顺序触发 input 事件，从提交查询到首屏 DOM 更新，使用页脚计时（毫秒，保留一位小数）。不含物理按键、输入法和显示器刷新。逐次核对命中总数。"
    };
    if (process.argv.includes("--memory")) {
      await delay(1000);
      data.version = await page.evaluate(() => version);
      data.memory = JSON.parse(execFileSync(process.env.PYTHON || "python",
        ["-B", path.join(__dirname, "desktop_memory.py"), String(app.pid)],
        { windowsHide: true, encoding: "utf8" }));
    }
    console.log(data);
    fs.writeFileSync(path.join(out, label + ".json"), JSON.stringify({ ...data, rows }, null, 2));
    const sample = summary.queries.find(q => q.query === "报告") || summary.queries.find(q => q.query === "windows");
    await page.fill("#searchbox input", sample.query);
    await page.waitForFunction(n => Number(document.getElementById("total").innerText.replace(/\D/g, "")) === n, sample.hits);
    await delay(300);
    await page.screenshot({ path: path.join(out, label + ".png") });
  } finally {
    if (page) await page.locator('[data-cmd="close"]').click({ timeout: 1700 }).catch(() => {});
    if (browser) await browser.close().catch(() => {});
    for (let i = 0; i < 20 && app.exitCode === null; i++) await delay(100);
    if (app.exitCode === null) app.kill();
    await delay(450);
    // Only the unique directory created for this test is eligible for removal.
    if (path.dirname(home) === path.resolve(os.tmpdir()) && /^focus-ui-[a-z0-9]{6}$/i.test(path.basename(home))) {
      fs.rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 120 });
    }
  }
}
run().catch(error => { console.error(error); process.exitCode = 1; });

