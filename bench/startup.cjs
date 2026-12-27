// Windows desktop startup and offline-update test. No existing user profile is touched.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");

const target = path.resolve(process.argv[2] || path.join(__dirname, "..", "dist", "Focus.exe"));
const python = process.env.PYTHON || "python";
const hash = p => require("node:crypto").createHash("sha256").update(fs.readFileSync(p)).digest("hex");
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


async function checkExclusions(page, reused, search, capture) {
  // Exercise the actual desktop settings file and indexed search worker.
  const values = [".git", ".tmp", ".tar.gz"];
  const openExclusions = async () => {
    await page.click("#filters");
    await page.click('#popover [data-key="exclude"]');
  };
  if (!reused) {
    await openExclusions();
    await page.fill("#suffix-input", "D:\\temp");
    await page.click("#suffix-apply");
    assert(await page.isVisible("#suffix-error"), "Paths must not be treated as suffixes");
    assert.equal(await page.inputValue("#suffix-input"), "D:\\temp");
    assert(await page.locator("#suffix-input").evaluate(el => document.activeElement === el));
    await page.fill("#suffix-input", ".git、tmp，.GIT");
    assert(!await page.isVisible("#suffix-error"), "Correction should clear the error");
    await page.press("#suffix-input", "Enter");
    await page.waitForSelector("#suffix-list button");
    assert.equal(await page.locator("#suffix-list button").count(), 2);
    await page.fill("#suffix-input", "*.TAR.GZ");
    await page.click("#suffix-apply");
  }
  assert.deepEqual(await page.evaluate(()=>prefs.exclude), {suffixes:values, folders:true});
  await page.fill('#searchbox input','');
  await page.waitForFunction(()=>!waiting && count>5);
  const active = page.locator("#active");
  assert.equal(await active.boundingBox(), null, "Persistent exclusions must not occupy a row");
  if (capture) await page.screenshot({path:capture});
  await page.click("#filters");
  await page.click('#popover [data-key="case"]');
  assert.equal(await active.locator("button").count(), 1);
  await active.locator('[data-remove="case"]').click();
  assert.equal(await active.boundingBox(), null);
  await search("repo-sample",0);
  assert.equal(await active.boundingBox(), null);
  assert.match(await page.locator("#empty").textContent(), /筛选.*排除文件后缀/);
  await search("object-sample",0);
  await search("draft-sample",0);
  await search("archive-sample",0);
  await search(".git",1);
  assert.equal(await page.locator(".row .label").first().textContent(), ".gitignore");
  await page.click("#options");
  await page.click("#edit-exclusions");
  assert.equal(await page.locator("#suffix-list button").count(), 3);
  if (reused) {
    await page.uncheck("#suffix-folders");
    await page.click("#suffix-apply");
    await page.waitForFunction(()=>!waiting && count===2);
    await search("object-sample",1);
    await openExclusions();
    await page.click('[data-suffix=".git"]');
    await page.click("#suffix-apply");
    await search("repo-sample",1);
    await openExclusions();
    await page.click("#suffix-clear");
    await page.click("#suffix-apply");
    assert.equal(await active.boundingBox(), null);
    await search("draft-sample",1);
    await search("archive-sample",1);
    console.log("PASS persisted exclusions, files-only switch, removal and clearing");
  } else {
    if (process.argv[4]) await page.locator("#modal").screenshot({path:process.argv[4]});
    await page.click("#suffix-clear");
    await page.click("#suffix-cancel");
    await search("draft-sample",0);
    console.log("PASS suffix exclusion via Filters, compound suffix, dot-directory, cancel");
  }
}

// The search field shares the native drag strip. Verify real pointer and
// keyboard behavior in the WebView, including recovery from a bad query.
async function checkToolbar(page) {
  const input = page.locator("#searchbox input");
  const initial = page.viewportSize() || await page.evaluate(() => ({width:innerWidth,height:innerHeight}));
  await input.fill("sample");
  await input.dblclick({position:{x:18, y:15}});
  assert.equal(await input.evaluate(e => e.value.slice(e.selectionStart, e.selectionEnd)), "sample");
  assert.deepEqual(await page.evaluate(() => ({width:innerWidth,height:innerHeight})), initial);
  await page.click("#filters");
  await page.keyboard.press("ArrowDown");
  assert.equal(await page.evaluate(() => document.activeElement.dataset.key), "path");
  await page.keyboard.press("Escape");
  assert.equal(await page.locator("#filters").getAttribute("aria-expanded"), "false");
  assert.equal(await input.inputValue(), "sample");
  await page.click("#filters");
  await page.click('#popover [data-key="regex"]');
  await input.fill("(");
  await page.waitForSelector("#empty:not([hidden]) button");
  const error = await page.innerText("#empty");
  assert.match(error, /正则表达式/);
  assert.doesNotMatch(error, /regex parse error|unclosed group/);
  await page.click("#empty button");
  assert.equal(await input.inputValue(), "(");
  assert(await input.evaluate(e => e === document.activeElement));
  // Drive WebView2's IME path. Intermediate pinyin must not replace results
  // or submit a second search when the same text arrives in the input event.
  const cdp = await page.context().newCDPSession(page);
  try {
    await input.selectText();
    const previousId = await page.evaluate(() => id);
    for (const text of ["ji", "jidu"]) {
      await cdp.send("Input.imeSetComposition", {
        text, selectionStart: text.length, selectionEnd: text.length
      });
      assert.equal(await input.inputValue(), text);
      assert.equal(await page.evaluate(() => id), previousId);
    }
    await cdp.send("Input.insertText", {text:"季度报告"});
    await page.waitForFunction(() => !composing && lastText === "季度报告");
    assert.equal(await page.evaluate(() => id), previousId + 1);
    console.log("PASS IME intermediate text ignored and committed text searched once");
  } finally {
    await cdp.detach();
  }
  await page.waitForFunction(() => !waiting && count === 1);
  await page.click('#active [data-remove="regex"]');
  await page.waitForFunction(() => !waiting && count === 1);
  await page.keyboard.press("F1");
  await page.click('.tabs [aria-controls="shortcuts"]');
  assert(await page.isVisible("#shortcuts"));
  await page.keyboard.press("Escape");
  await page.waitForSelector("#modal", {state:"hidden"});
  await page.keyboard.press("Control+f");
  assert.equal(await input.inputValue(), "季度报告");
  // The same virtual row can successively represent different file formats.
  for (const [term, type] of [["预算表","sheet"],["资料库","folder"],["封面","image"],["季度报告","pdf"]]) {
    await input.fill(term);
    await page.waitForFunction(() => !waiting && count === 1);
    const row = page.locator(".row.selected");
    assert((await row.locator(".label").textContent()).includes(term));
    assert(await row.locator(".fileicon.f-" + type).isVisible());
    if (type !== "folder") assert(await row.locator(".fileicon path").last().getAttribute("d"));
  }
  await page.click("#detail");
  for (const command of ["open","reveal","copy"]) {
    assert(await page.isVisible('#inspector [data-act="' + command + '"]'));
  }
  await page.click("#inspector [data-act=star]");
  assert(await page.isVisible(".row.selected .markStar"));
  await page.keyboard.press("Control+2");
  await page.waitForSelector(".tile.selected .markStar:not([hidden])");
  await page.keyboard.press("Control+1");
  await page.click("#inspector [data-act=star]");
  assert(!await page.isVisible(".row.selected .markStar"));
  await page.click("#inspector [data-act=info]");
  assert(!await page.isVisible("#inspector"));
  console.log("PASS file icons, local details and favorites in both views");
  console.log("PASS title-bar search, keyboard filters, regex recovery and help");
}

function attributes(file, ...flags) {
  execFileSync(path.join(process.env.SystemRoot, "System32", "attrib.exe"), [...flags, file], {windowsHide:true});
}

async function session(dir, home, reused, capture, expectedCache = reused, previous = null) {
  const app = spawn(previous || target, ["--root",dir], {
    windowsHide:true, stdio:"ignore", env:{...process.env,LOCALAPPDATA:home,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:"--remote-debugging-port=0 --no-first-run"}
  });
  const probe = spawn(python, [path.join(__dirname,"native_frame.py"),String(app.pid)], {windowsHide:true});
  probe.stdout.pipe(process.stdout); probe.stderr.pipe(process.stderr);
  const observed = new Promise(resolve=>probe.on("exit",resolve));
  let page, browser;
  try {
    for (let i=0;i<100 && !browser && app.exitCode===null;i++) {
      await delay(150);
      try {
        const port=findPort(home);
        if (port) browser = await chromium.connectOverCDP("http://127.0.0.1:"+port,{timeout:1200});
      } catch (_) { /* A previous WebView's port file may be stale. */ }
    }
    assert(browser, "WebView did not start");
    const ctx = browser.contexts()[0];
    page = ctx.pages()[0] || await ctx.waitForEvent("page");
    page.setDefaultTimeout(9000);
    await page.waitForFunction(()=>typeof state!=="undefined" && ready && state.accelerated && !state.busy && !state.restoring && !state.checking);
    const status = await page.evaluate(()=>({cached:state.cache, indexed:state.count, accelerated:state.accelerated, issues:state.issues,
      version, css:[innerWidth,innerHeight],dpr:devicePixelRatio}));
    console.log(status);
    assert.equal(status.cached,expectedCache);
    assert.deepEqual(status.issues,[]);
    const search = async (q,n)=>{
      await page.fill('#searchbox input',q);
      await page.waitForFunction(n=>!waiting && count===n,n);
    };
    await search("季度报告",reused ? 0 : 1);
    await search("变更项目",reused ? 1 : 0);
    await search("离线新增",reused ? 1 : 0);
    await search("设计",1);
    assert.equal(await observed,0);
    if (previous) {
      await search("protected-sample", 3);
      console.log("PASS previous build indexed the hidden system file, folder and child");
      return;
    }
    await search("protected-sample", 0);
    await search("system-only", 1);
    await search("ordinary-hidden", 1);
    if (!reused) {
      const file = path.join(dir, "ordinary-hidden.txt");
      attributes(file, "+H", "+S");
      await page.waitForFunction(()=>!waiting && count===0);
      attributes(file, "-S", "+H");
      await page.waitForFunction(()=>!waiting && count===1);
      console.log("PASS live attribute changes filtered and restored an ordinary hidden file");
    }
    console.log("PASS hidden+system removed, ordinary hidden and system-only retained");
    if (!reused) await checkToolbar(page);
    if (!reused || expectedCache) await checkExclusions(page,reused,search,capture);
    const button = page.locator('[data-cmd="max"]');
    await button.click();
    await page.waitForFunction(width=>innerWidth!==width && document.body.classList.contains("maximized"),status.css[0]);
    const desktopWidth = await page.evaluate(()=>innerWidth);
    const restored = () => page.waitForFunction(size =>
      innerWidth===size[0] && innerHeight===size[1] && !document.body.classList.contains("expanded"),status.css);
    await button.click();
    await restored();
    if (!reused) {
      await page.dblclick('header .spacer');
      await page.waitForFunction(()=>document.body.classList.contains("maximized"));
      await page.dblclick('header .spacer');
      await restored();
      await page.click('#sysmenu');
      await page.click('#popover [data-key=full]');
      await page.waitForFunction(()=>document.body.classList.contains("maximized"));
      await page.click('#max');
      await restored();
      for (const [index, fraction] of [[0,1/2],[2,2/3],[4,1/3],[7,1/3]]) {
        // Let Windows finish its restore animation before positioning the mouse.
        await delay(330);
        await page.mouse.move(12,82);
        await delay(90);
        await button.hover();
        const zone = page.locator('#snap button').nth(index);
        try {
          await zone.waitFor({state:"visible",timeout:2100});
        } catch (err) {
          if (err.name !== "TimeoutError") throw err;
          // The system cursor may interrupt CDP hover during restore.
          console.log("Retrying hover after restore",index);
          await page.mouse.move(100,95);
          await delay(200);
          await button.hover();
          await zone.waitFor({state:"visible",timeout:2300});
        }
        await zone.click();
        await page.waitForFunction(()=>document.body.classList.contains("expanded") && !document.body.classList.contains("maximized"));
        await delay(180);
        const actual = await page.evaluate(()=>[innerWidth,innerHeight]);
        console.log("Snap",index,actual);
        assert(Math.abs(actual[0]-Math.max(desktopWidth*fraction,360))<=3,"Unexpected work area fraction");
        await button.click();
        await restored();
      }
      await button.focus();
      await page.keyboard.press("ArrowDown");
      await page.waitForSelector("#snap:visible");
      await page.keyboard.press("Escape");
      await page.waitForSelector("#snap",{state:"hidden"});
      console.log("PASS live caption, title double-click, menu, four layouts, keyboard and restore");
    }
    if (reused) {
      await page.fill("#searchbox input", "");
      await page.waitForFunction(()=>!waiting && count===state.count);
      await page.click("#detail");
      await page.click(".row[data-i='3']");
      const snapshot = () => page.evaluate(()=>[count, selected, $("space").innerText, $("inspector").innerText]);
      const before = await snapshot();
      const changed = path.join(dir, "空查询测试.tmp");
      fs.writeFileSync(changed, "1");
      await page.waitForFunction(n=>state.count===n+1,before[0]);
      await delay(1400);
      assert.deepEqual(await snapshot(), before);
      await page.keyboard.press("Control+r");
      await page.waitForFunction(n=>!waiting && count===n+1,before[0]);
      fs.unlinkSync(changed);
      await page.waitForFunction(n=>state.count===n,before[0]);
      await delay(1200);
      assert.equal(await page.evaluate(()=>count),before[0]+1);
      await page.keyboard.press(expectedCache ? "Control+r" : "F5");
      await page.waitForFunction(n=>!waiting && count===n,before[0]);
      console.log("PASS stable empty query, selected item, inspector, Ctrl+R", expectedCache ? "" : "and F5");
      await page.click("#detail");
      const p = path.join(dir,'动态样本.md');
      fs.writeFileSync(p,'sync');
      await search('动态样本',1);
      fs.unlinkSync(p);
      await search('动态样本',0);
    }
  } finally {
    if (page) await page.locator('[data-cmd=close]').click({timeout:1700}).catch(()=>{});
    if (browser) await browser.close().catch(()=>{});
    for (let i=0;i<30 && app.exitCode===null;i++) await delay(100);
    if (app.exitCode===null) app.kill();
    await delay(500);
  }
}

async function run() {
  assert(fs.existsSync(target));
  const base=fs.mkdtempSync(path.join(os.tmpdir(),'focus-run-'));
  const dir=path.join(base,'项目资料'), home=path.join(base,'profile');
  try {
    fs.mkdirSync(dir); fs.mkdirSync(home);
    for (const name of ['季度报告.pdf','设计稿.fig','预算表.xlsx','产品手册.docx','封面.png','项目归档.zip','发布记录.md','示例代码.rs'])
      fs.writeFileSync(path.join(dir,name),'Example');
    fs.mkdirSync(path.join(dir,'资料库'));
    fs.mkdirSync(path.join(dir,'.git'));
    for (const name of [".gitignore", "repo-sample.GIT", "draft-sample.tmp", "archive-sample.tar.gz", ".git/object-sample"]) {
      fs.writeFileSync(path.join(dir,name),"test");
    }
    const protectedDir = path.join(dir,"protected-sample-dir");
    fs.mkdirSync(protectedDir);
    fs.writeFileSync(path.join(protectedDir, "protected-sample-child.txt"), "test");
    attributes(protectedDir, "+H", "+S");
    for (const [name, ...flags] of [["protected-sample", "+H", "+S"], ["ordinary-hidden.txt", "+H"], ["system-only.txt", "+S"]]) {
      const file=path.join(dir, name);
      fs.writeFileSync(file, "test");
      attributes(file, ...flags);
    }
    if (process.env.FOCUS_PREVIOUS_EXE)
      await session(dir,home,false,undefined,false,process.env.FOCUS_PREVIOUS_EXE);
    await session(dir,home,false,process.argv[3]);
    const data=path.join(home,'FocusSearch');
    const snapshot=path.join(data,fs.readdirSync(data).find(p=>p.startsWith('scope-')),'index-v3.dat');
    const before=hash(snapshot);
    fs.renameSync(path.join(dir,'季度报告.pdf'),path.join(dir,'变更项目.pdf'));
    fs.writeFileSync(path.join(dir,'资料库','离线新增.txt'),'new');
    await session(dir,home,true);
    assert.equal(hash(snapshot),before,"Base index was rewritten");
    console.log("PASS. Same saved index, offline additions and renames, live updates, maximize and restore.");
    // Simulate an upgrade in this newly-created, isolated application profile.
    const legacy=path.join(path.dirname(snapshot),"index-v2.dat");
    const text=["FOCUS/1",JSON.stringify(dir+"\\"),JSON.stringify(["设计稿.fig",false,7,1714060800]),"END",""].join("\n");
    fs.writeFileSync(legacy,text,{flag:"wx"});
    fs.unlinkSync(snapshot);
    await session(dir,home,true,undefined,false);
    assert.equal(fs.readFileSync(legacy,"utf8"),text);
    assert(fs.statSync(snapshot).size>0);
    console.log("PASS. Old index is intact, new snapshot saved.");
  } finally {
    if(path.dirname(base)===path.resolve(os.tmpdir()) && /^focus-run-[a-z0-9]{6}$/i.test(path.basename(base)))
      fs.rmSync(base,{recursive:true, force:true,maxRetries:12,retryDelay:150});
  }
}
run().catch(e=>{console.error(e);process.exitCode=1});

