// Offline layout checks. Run "node bench/layout.cjs <output-directory>" with
// Playwright and Chrome installed. These are CSS viewport sizes, not Win32
// outer-window dimensions. Device scale is emulated by Chromium.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const {chromium} = require("playwright");
const out = path.resolve(process.argv[2] || "bench-local/layout");
const cases = [
  [360, 650, 1.5], [427, 684, 1.5], [480, 320, 1], [560, 360, 1.25], [640, 360, 2], [720, 440, 1],
  [496, 480, 1], [650, 420, 1.25], [651, 420, 1], [715, 420, 1.5], [716, 420, 1.25],
  [853, 480, 1.5], [1024, 576, 1.25], [1124, 689, 1],
  [1280, 720, 1.5], [1536, 864, 1.25], [1920, 1080, 2],
];
const load = file => fs.readFileSync(path.join(__dirname, "../ui", file), "utf8");
const html = load("index.html")
  .replace("<!--APP_ICON-->", () => load("focus.svg"))
  .replace("/*STYLE*/", () => load("style.css"))
  .replace("/*SCRIPT*/", () => load("app.js"));

function installMock() {
  window.layoutCommands = [];
  const channel = new EventTarget();
  const reply = data => queueMicrotask(() => channel.dispatchEvent(new MessageEvent("message", {data})));
  window.layoutReply = reply;
  const kinds = [["doc","pdf"],["folder",""],["doc","docx"],["image","png"],["music","wav"],
                 ["video","mp4"],["archive","zip"],["code","rs"],["app","exe"]];
  const long = "年度工作报告与项目计划".repeat(7);
  const drives = ["C:\\","D:\\","E:\\","E:\\项目资料\\" + long + "\\"];
  const first = "年度报告 · 设计交付清单.pdf";
  let matches = 1234567;
  channel.postMessage = msg => {
    if (["close","min","max"].includes(msg.cmd)) window.layoutCommands.push(msg.cmd);
    if (msg.cmd === "init") {
      reply({type:"init", drives, prefs:{theme:"auto"}, hotkey:true});
      reply({type:"status", busy:false, cache:true, accelerated:true, count:matches, scanned:matches,
        issues:[], skipped:0});
    }
    if (msg.cmd === "search" || msg.cmd === "page") {
      if (msg.cmd === "search") {
        matches = msg.text === "none-987" ? 0 : msg.text ? 1734 : 1234567;
        window.lastLayoutQuery = msg.text;
        window.lastLayoutId = msg.id;
      }
      const start = msg.row || 0;
      const rows = Array.from({length: Math.max(0, Math.min(160, matches-start))}, (_, offset) => {
        const n = start + offset;
        const [kind, suffix] = kinds[n % kinds.length];
        const name = n === 0 ? first : (n === 2 ? long : "设计报告 " + (2026 - n % 10) + " · " + n) +
          (suffix ? "." + suffix : "");
        return [name, n === 2 ? drives[3] : "D:\\项目资料\\设计报告\\", kind, 12808010 + n, 1794701000 - n * 9457];
      });
      reply({type:"page", id:msg.id, count:matches, start, rows, reset:msg.cmd==="search"});
    }
  };
  window.chrome ||= {};
  window.chrome.webview = channel;
}

// Test center hit targets instead of relying on click() auto-scrolling elements
// into view. Normal vertical scrolling inside nav, dialog and results is allowed.
async function exercise(step) {
  const $ = q => document.querySelector(q);
  const all = q => Array.from(document.querySelectorAll(q));
  const issues = [];
  const issue = message => issues.push(message);
  const shown = e => e && !!e.getClientRects().length && getComputedStyle(e).visibility !== "hidden";
  const frame = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const hit = (e, name) => {
    if (!shown(e)) return issue(name + " hidden");
    const r = e.getBoundingClientRect();
    if (r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1)
      return issue(name + " outside viewport");
    const over = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    if (!e.contains(over)) issue(name + " covered by " + (over?.id || over?.tagName || "nothing"));
  };
  const overflow = selectors => {
    for (const e of all(selectors)) {
      if (shown(e) && e.scrollWidth > e.clientWidth + 2)
        issue((e.id || e.className || e.tagName) + " overflows horizontally by " +
          (e.scrollWidth - e.clientWidth) + " px");
    }
  };
  const bar = () => {
    overflow("html,body,#shell,aside,nav,main,header,.brandBar,.asideFoot,#tools,#searchbox,#active," +
             "#split,#results,#scroll,#cols,.row:first-child,#inspector,footer");
    overflow("#caption, #views, .history");
    for (const drive of all("#nav [data-letter]")) {
      if (!shown(drive)) continue;
      const label = drive.querySelector("span");
      if (shown(label)) {
        if (label.scrollWidth > label.clientWidth + 1) issue("drive letter clipped");
      } else if (!["::before","::after"].some(p => getComputedStyle(drive,p).content.includes(drive.dataset.letter))) {
        issue("missing compact drive letter");
      }
    }
    for (const q of ["#searchbox input","#filters","#progress","#options","#collapse"])
      hit($(q), q);
    if (!document.body.matches(".mini:not(.drawer)")) hit($("#sysmenu"), "Focus menu");
    const captions = all("#caption button");
    if (captions.map(b=>b.id).join() !== "min,max,exit" ||
        captions.map(b=>b.dataset.cmd).join() !== "min,max,close") issue("window command order");
    for (const b of captions) {
      hit(b,b.id);
      const r=b.getBoundingClientRect();
      if (r.width < (innerWidth<=495 ? 39 : 46) || r.height<32) issue(b.id+" target too small");
    }
    const close = $("#exit");
    if (close) {
      const r=close.getBoundingClientRect();
      if (Math.abs(innerWidth-r.right)>1 || r.top>1) issue("close not flush with top right");
      for (const [x,y] of [[innerWidth-8,8],[innerWidth-6,r.height/2],[r.left+5,r.bottom-5]]) {
        if (!close.contains(document.elementFromPoint(x,y))) issue("close target obstructed");
      }
    }
    const compact = innerWidth <= 715;
    if (compact) hit($("#more"), "more");
    else if (shown($("#more"))) issue("unexpected overflow button");
    for (const key of ["list","grid","detail","help"]) {
      if (!compact) hit($("#"+key),key);
      else if (shown($("#"+key))) issue("duplicate "+key);
    }
    if (!shown($("#prev")) || !shown($("#next"))) {
      if (!compact) issue("history inaccessible");
    }
    for (const e of all("#active button, #cols button, #prev, #next"))
      if (shown(e)) hit(e, e.id || e.textContent);
    if ($("#scroll").clientHeight < 60) issue("results height " + $("#scroll").clientHeight);
    if ($("#searchbox input").clientWidth < 95) issue("search input too narrow");
  };
  const click = q => {
    let e = $(q);
    if (["#list","#grid","#detail","#help","#prev","#next"].includes(q) && !shown(e)) {
      hit($("#more"),"more for "+q);
      $("#more")?.click();
      overflow("#popover");
      e = $('#popover [data-key="'+q.slice(1)+'"]');
      hit(e,"more item "+q);
    }
    if (!e) issue("Missing " + q);
    else e.click();
  };
  const input = value => {
    const e = $("#searchbox input");
    e.value = value;
    e.dispatchEvent(new Event("input", {bubbles:true}));
  };
  const list = () => {
    const first = $(".row .label");
    if (!shown(first) || first.clientWidth < 38) issue("file name hidden or too narrow");
    if (!shown($(".row .fileicon"))) issue("file icon missing");
  };
  const dialog = async q => {
    click(q);
    await frame();
    if (!$("#modal").open) issue(q + " did not open modal");
    overflow("#modal, #modal .pair, #modal .sample");
    hit($("#dismiss"), "close " + q);
    if (q === "#options") {
      window.layoutReply({type:"toast",msg:"无法保存偏好设置"});
      await frame();
      const note = $("#modal #dialog-notice");
      if (!shown(note) || !note.textContent.includes("无法保存")) issue("save error obscured");
      hit($("#dismiss"), "close after save error");
    }
    if (q === "#help") {
      click('.tabs [aria-controls="shortcuts"]');
      if (!shown($("#shortcuts")) || shown($("#examples"))) issue("shortcut switch failed");
      overflow(".keyRow");
    }
    if (q === "#progress") {
      $("#rebuild")?.scrollIntoView({block:"nearest"});
      hit($("#rebuild"), "rebuild from index status");
      hit($("#dismiss"), "close after scrolling");
    }
    click("#dismiss");
  };

  if (step === "list") {
    await document.fonts.ready;
    await frame();
    bar();
    list();
    if (innerWidth > 715 && $("#tools").getBoundingClientRect().bottom >
        $("header").getBoundingClientRect().bottom + 1) issue("search left the title bar");
    if (innerWidth <= 715 && $("#tools").getBoundingClientRect().top <
        $("#caption").getBoundingClientRect().bottom - 1) issue("search overlapping caption");
    if (shown($('[aria-controls="types"]'))) {
      const before = shown($("#types"));
      click('[aria-controls="types"]');
      if (shown($("#types")) === before) issue("type disclosure stuck");
      click('[aria-controls="types"]');
    }
    const nav = $("#nav");
    nav.scrollTop = nav.scrollHeight;
    const last = all("#nav button[data-n=drive]").at(-1);
    hit(last, "last location");
    last?.click();
    await frame();
    bar();
    const location = $("h1").textContent;
    click("#prev");
    await frame();
    if ($("h1").textContent===location) issue("back did not change location");
    click("#next");
    await frame();
    if ($("h1").textContent!==location) issue("forward failed");
    click("#nav button[data-n=all]");
    nav.scrollTop = 0;
    await frame();
    if (!$("#total").textContent.includes("1,234,567")) issue("initial result count mismatch");
  } else if (step === "paging") {
    $("#scroll").focus();
    const press = key => $("#scroll").dispatchEvent(new KeyboardEvent("keydown",{key,bubbles:true}));
    const selected = index => {
      const el = $(".selected");
      if (el?.dataset.i !== String(index) || el.getAttribute("aria-selected") !== "true")
        issue("selection lost at " + index);
      else hit(el, "selection " + index);
    };
    press("End");
    await frame();
    await frame();
    selected(1234566);
    click("#grid");
    await frame();
    await frame();
    selected(1234566);
    press("ArrowLeft");
    await frame();
    selected(1234565);
    click("#list");
    await frame();
    await frame();
    selected(1234565);
    press("Home");
    await frame();
    await frame();
    selected(0);
  } else if (step === "detail") {
    input("报告");
    await frame();
    if (window.lastLayoutQuery !== "报告" || !$("#total").textContent.includes("1,734"))
      issue("search result not applied");
    hit($("#clear"), "clear");
    click("#detail");
    await frame();
    click('[data-i="2"]');
    $(".row[data-i='2']")?.dispatchEvent(new MouseEvent("mousedown", {bubbles:true}));
    await frame();
    bar();
    list();
    const panel = $("#inspector");
    if (!shown(panel)) issue("inspector missing");
    else {
      if (innerWidth <= 650 && panel.getBoundingClientRect().top <
          $("#results").getBoundingClientRect().bottom - 1) issue("details overlap narrow results");
      const active = $(".row.selected");
      if (!active || active.id !== $("#scroll").getAttribute("aria-activedescendant"))
        issue("selection not exposed to assistive technology");
      if (active?.querySelector(".label span:last-child")?.textContent !== ".docx")
        issue("long file name lost its extension");
      if (shown($("#inspector [data-act=properties]"))) {
        click("#inspector [data-act=properties]");
        if (!$("#modal").open || !$("#modal").textContent.includes(".docx")) issue("missing properties");
        click("#dismiss");
      }
      panel.scrollTop = panel.scrollHeight;
      for (const action of ["open", "reveal", "copy"]) hit($("#inspector [data-act=" + action + "]"), action);
      panel.scrollTop = 0;
    }
  } else if (step === "grid") {
    click("#detail");
    click("#grid");
    await frame();
    bar();
    if (!shown($(".tile .fileicon")) || !shown($(".tile .label"))) issue("grid item incomplete");
    const tiles = all(".tile");
    if (tiles.length < 2) issue("grid empty");
    else if (tiles[1].getBoundingClientRect().x < tiles[0].getBoundingClientRect().right - 1)
      issue("grid tiles overlap");
    click("#collapse");
    await frame();
    bar();
    if (!shown($("#prev"))) {
      click("#more");
      for (const key of ["prev","next","list","grid","detail","help"])
        hit($("#popover [data-key="+key+"]"),"drawer more "+key);
      document.dispatchEvent(new MouseEvent("mousedown",{bubbles:true}));
    }
  } else if (step === "dialogs") {
    click("#collapse");
    click("#list");
    await frame();
    list();
    await dialog("#options");
    await dialog("#help");
    await dialog("#progress");
    for (const key of ["case", "path", "regex"]) {
      click("#filters");
      overflow("#popover");
      if ($("#popover").clientWidth > 280) issue("oversized filter menu");
      hit($("#popover [data-key=" + key + "]"), key + " menu item");
      click("#popover [data-key=" + key + "]");
      await frame();
    }
    bar();
    if (all("#active button").length !== 3) issue("active filter count");
    click("#filters");
    click("#popover [data-key=reset]");
    await frame();
    input("报告");
    await frame();
    const id = window.lastLayoutId;
    window.layoutReply({type:"error", id:id-1, msg:"stale"});
    await frame();
    if (shown($("#empty"))) issue("stale error replaced valid results");
    window.layoutReply({type:"error", id, msg:"internal error details"});
    await frame();
    if (!shown($("#empty button")) || $("#empty").textContent.includes("internal error details"))
      issue("query failure not safely presented");
    click("#empty button");
    if (document.activeElement !== $("#searchbox input") || $("#searchbox input").value !== "报告")
      issue("failed query lost focus or input");
    input("文档");
    await frame();
    if (shown($("#empty"))) issue("results did not recover after a failed query");
    list();
    input("none-987");
    await frame();
    if (!shown($("#empty"))) issue("empty state missing");
    overflow("#empty");
    click("#empty button");
    await frame();
    if (shown($("#empty")) || $("#searchbox input").value) issue("empty search recovery failed");
    list();
  } else if (step === "caption") {
    for (const key of ["min","max","exit"]) click("#"+key);
    if (window.layoutCommands.join()!=="min,max,close") issue("caption commands not sent");
  } else if (step === "snap") {
    hit($("#snap"),"snap panel");
    overflow("#snap");
    const zones = all("#snap button");
    if (zones.length<2) issue("snap targets missing");
    for (const zone of zones) hit(zone,"snap target");
  }
  return {step, issues:[...new Set(issues)]};
}

async function run() {
  fs.mkdirSync(out, {recursive:true});
  const report = [];
  const browser = await chromium.launch({channel:process.env.FOCUS_CHROME_CHANNEL || "chrome", headless:true});
  try {
    for (const [width, height, dpr] of cases) {
      const id = width + "x" + height + "@" + dpr;
      const summary = {id, width, height, dpr, steps:[], errors:[]};
      report.push(summary);
      const page = await browser.newPage({viewport:{width,height}, deviceScaleFactor:dpr,
        colorScheme:width===853 ? "dark" : "light", reducedMotion:"reduce"});
      page.on("pageerror", e => summary.errors.push(e.message));
      try {
        await page.route("**/*", route => route.abort());
        await page.evaluate(installMock);
        await page.setContent(html);
        for (const step of ["list", "paging", "detail", "grid", "dialogs", "caption"]) {
          const checks = await page.evaluate(exercise, step);
          summary.steps.push(checks);
          if ((step === "list" || step === "detail" && width <= 853 || step === "grid" && width === 853)
              && !process.argv.includes("--no-png")) {
            const png = await page.screenshot({path:path.join(out, id + "-" + step + ".png")});
            if (Math.abs(png.readUInt32BE(16) - width*dpr) > 1 ||
                Math.abs(png.readUInt32BE(20) - height*dpr) > 1)
              summary.errors.push("physical pixel dimensions differ from selected DPI");
          }
        }
        if ([560,1124].includes(width)) {
          await page.hover("#max",{timeout:2000});
          await page.waitForSelector("#snap:visible",{timeout:2000});
          summary.steps.push(await page.evaluate(exercise,"snap"));
          await page.mouse.move(10,height-15);
          await page.waitForSelector("#snap",{state:"hidden",timeout:2000});
        }
      } catch (err) {
        summary.errors.push(err.message);
      } finally {
        await page.close();
      }
      const errors = summary.errors.concat(summary.steps.flatMap(s => s.issues.map(i => s.step + " " + i)));
      console.log(id, errors.length ? errors.join(" | ") : "PASS");
      if (errors.length) process.exitCode = 1;
    }
  } finally {
    await browser.close();
    fs.writeFileSync(path.join(out, "layout.json"), JSON.stringify(report,null,2));
  }
}
run().catch(e => {console.error(e); process.exitCode = 1;});
