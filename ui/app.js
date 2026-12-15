"use strict";
const $ = (id) => document.getElementById(id);
const symbols = {
  restoreWin:"M8 8V6q0-2 2-2h8q2 0 2 2v8q0 2-2 2h-2M6 8h8q2 0 2 2v8q0 2-2 2H6q-2 0-2-2v-8q0-2 2-2Z",pane:"M5 3.75h14A2.25 2.25 0 0 1 21.25 6v12a2.25 2.25 0 0 1-2.25 2.25H5A2.25 2.25 0 0 1 2.75 18V6A2.25 2.25 0 0 1 5 3.75ZM13.5 4v16M16 8h2.75M16 11.5h2.75M16 15h1.5",more:"M5 12h.2M12 12h.2M19 12h.2", minus:"M5 12h14", square:"M5 5h14v14H5Z",
  search: "M19 19l-4-4 M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0 M16 16l5 5",
  panel: "M5 3.75h14A2.25 2.25 0 0 1 21.25 6v12a2.25 2.25 0 0 1-2.25 2.25H5A2.25 2.25 0 0 1 2.75 18V6A2.25 2.25 0 0 1 5 3.75ZM9 4v16M5.6 8h.65M5.6 11.5h.65",
  all: "M3 5q0-2 2-2h4v7H3ZM15 3h4q2 0 2 2v5h-6ZM3 14h6v7H5q-2 0-2-2ZM15 14h6v5q0 2-2 2h-4Z",
  recent: "M5 6a9 9 0 1 1-2 9M5 2v5H1M12 7v5l3 2",
  stars: "m12 2 3 6.5 7 1-5 5 .9 7-5.9-3.4L6 21.5l1-7-5-5 7-1Z",
  folder: "M2 7V6a2 2 0 0 1 2-2h5l2 2h9a2 2 0 0 1 2 2v10q0 2-2 2H4q-2 0-2-2ZM2 9h20",
  doc: "M6 2h8l5 5v13q0 2-2 2H6q-2 0-2-2V4q0-2 2-2ZM13 2v6h6M8 12h7m-7 4h7",
  image:
    "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2ZM4 17l5-5 4 4 2-2 5 5M17 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0",
  video: "M4 5h10q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM16 10l6-4v12l-6-4",
  music:
    "M9 18V5l11-2v13M9 9l11-2M9 18a3 2.5 0 1 1-6 0 3 2.5 0 1 1 6 0M20 16a3 2.5 0 1 1-6 0 3 2.5 0 1 1 6 0",
  archive: "M2 4h20v5H2ZM4 9v10q0 2 2 2h12q2 0 2-2V9m-10 4h4",
  code: "m7 7-5 5 5 5M17 7l5 5-5 5m-3-14-4 18",
  app: "M12 2 3 7v10l9 5 9-5V7ZM3 7l9 5 9-5M12 12v10M8 5l9 5",
  drive: "M2 15l3-10h14l3 10v4q0 2-2 2H4q-2 0-2-2ZM2 15h20m-16 3h.1M9 18h.1",
  gear: "M10 2h4l.7 2.7 2 .9 2.6-1.1 2.1 3.3-1.8 2.1v3.8l1.8 2.4-2.1 3.3-2.6-1.1-2 .9L14 22h-4l-.8-2.8-2-.9-2.6 1.1-2-3.3 1.8-2.4V10L2.6 7.8l2-3.3 2.6 1.1 2-.9ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0",
  refresh: "M20 10a8 8 0 1 0-1 7m1-13v6h-6",
  back: "M20 12H4m7-7-7 7 7 7",
  next: "M4 12h16m-7-7 7 7-7 7",
  down: "m5 9 7 7 7-7",
  up: "m5 15 7-7 7 7",
  list: "M8.5 5.25H21M8.5 12H21M8.5 18.75H21M3.25 5.25h.75M3.25 12H4m-.75 6.75H4",
  grid: "M4.25 3h5A1.25 1.25 0 0 1 10.5 4.25v5a1.25 1.25 0 0 1-1.25 1.25h-5A1.25 1.25 0 0 1 3 9.25v-5A1.25 1.25 0 0 1 4.25 3ZM15 3h4.5Q21 3 21 4.5V9q0 1.5-1.5 1.5H15q-1.5 0-1.5-1.5V4.5Q13.5 3 15 3ZM4.5 13.5H9q1.5 0 1.5 1.5v4.5Q10.5 21 9 21H4.5Q3 21 3 19.5V15q0-1.5 1.5-1.5ZM15 13.5h4.5q1.5 0 1.5 1.5v4.5q0 1.5-1.5 1.5H15q-1.5 0-1.5-1.5V15q0-1.5 1.5-1.5Z",
  info: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 11v6m0-10h.01",
  help: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4.5 2.6Q12 12.5 12 14M12 17h.01",
  filter:
    "M3 7h4m4 0h10M3 17h10m4 0h4M11 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  close: "M6 6l12 12M6 18 18 6",
  clear: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M8.5 8.5l7 7m-7 0 7-7",
  copy: "M8 8h13v13H8ZM15 5V3H3v12h2",
  open: "M13 4H4v16h16v-9M11 13 21 3M15 3h6v6",
  check: "M4 12l5 5L20 6",
  exclude: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M5 12h14",
  none: "",
};
$("icons").innerHTML =
  Object.entries(symbols)
    .map(([id, d]) => `<symbol id="i-${id}" viewBox="0 0 24 24"><path d="${d}"/></symbol>`)
    .join("") +
  `<linearGradient id="folderG" x2="0" y2="1"><stop stop-color="#94deff"/><stop offset="1" stop-color="#38a0f1"/></linearGradient>`;
const icon = (n) => `<svg class="icon" aria-hidden="true"><use href="#i-${n}"/></svg>`;
document.querySelectorAll("[data-icon]").forEach((e) => (e.innerHTML = icon(e.dataset.icon)));
const esc = (x) =>
  String(x ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
const input = document.querySelector("input"),
  scrollBox = $("scroll"),
  space = $("space"),
  pop = $("popover"),
  modal = $("modal");
$("sysmenu").innerHTML = $("brand").innerHTML;
const labels = {
  all: "全部项目",
  recent: "最近修改",
  stars: "我的收藏",
  folder: "文件夹",
  doc: "文档",
  image: "图片",
  video: "视频",
  music: "音频",
  archive: "压缩文件",
  code: "代码",
  app: "应用程序",
  other: "文件",
};
const channels = window.chrome?.webview;
function send(cmd, extra = {}) {
  channels?.postMessage({ cmd, ...extra });
}
const numbers = new Intl.NumberFormat("zh-CN");
const fmt = (n) => numbers.format(n || 0);
const date = (t) => {
  let d = new Date(t * 1e3),
    p = (n) => ("0" + n).slice(-2);
  return t
    ? `${d.getFullYear()}/${p(d.getMonth() + 1)}/${p(d.getDate())}  ${p(d.getHours())}:${p(d.getMinutes())}`
    : "—";
};
const bytes = (n) => {
  if (n < 1024) return n + " B";
  let u = Math.min(4, Math.floor(Math.log(n) / Math.log(1024)));
  return +(n / 1024 ** u).toFixed(1) + " " + ["B", "KB", "MB", "GB", "TB"][u];
};
// Each symbol uses one silhouette and optical weight, including at 20px.
const marks = {
  folder: '<path d="M2 6.5A2.5 2.5 0 0 1 4.5 4h4L11 6.6h8.5A2.5 2.5 0 0 1 22 9v8.5a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 17.5Z" fill="currentColor"/><path d="M2 10V6.5A2.5 2.5 0 0 1 4.5 4h4L11 6.6h8.5A2.5 2.5 0 0 1 22 9v1Z" fill="#fff" opacity=".3"/>',
  doc: "M8 8.5h8M8 12h8M8 15.5h4.5",
  pdf: "m7 16 4.9-9 2.2 6.4L17 15l-4.6-1-3.5.5Z",
  sheet: "M7 7h10v10H7zM7 10h10m-10 3.5h10M11 10v7",
  slide: "M6.5 7.5h11v8h-11zM12 15.5V18m-2 0h4",
  image: "M6 16.5l4.3-5 3.1 3.5 2-2.3 2.6 3.8zM15.3 8.4a1.15 1.15 0 1 0 0 .01",
  video: "M10 7.8v8.4l6.3-4.2z",
  music: "M10.1 16V8.2L17 6.8V14m-6.9 2a2 1.6 0 1 1-4 0 2 1.6 0 1 1 4 0m6.9-2a2 1.6 0 1 1-4 0 2 1.6 0 1 1 4 0",
  archive: "M6 7h12v3H6zm1 3v7.4h10V10m-6.6 3h3.2",
  code: "m9.4 8.6-3.6 3.4 3.6 3.4m5.2-6.8 3.6 3.4-3.6 3.4",
  app: "M7 7h3.5v3.5H7zm6.5 0H17v3.5h-3.5zM7 13.5h3.5V17H7zm6.5 0H17V17h-3.5z",
  other: "M8 6.5h5l3 3v8H8zM13 6.5v3h3",
};
function fileIconKey(r) {
  let key = r[2];
  if (key === "doc") {
    const ext = r[0].split(".").pop().toLowerCase();
    if (ext === "pdf") key = "pdf";
    if (["csv", "xlsx", "xls"].includes(ext)) key = "sheet";
    if (["ppt", "pptx"].includes(ext)) key = "slide";
  }
  return key;
}
function fileIcon(r) {
  const key = fileIconKey(r);
  const body = key === "folder" ? marks.folder :
    '<rect x="2" y="2" width="20" height="20" rx="5.3" fill="currentColor" fill-opacity=".13"/>' +
    '<path fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" d="' +
    (marks[key] || marks.other) + '"/>';
  return '<svg viewBox="0 0 24 24" class="fileicon f-' + key + '" aria-hidden="true">' + body + '</svg>';
}

let version = "0.4.0",
  drives = [],
  hotkey = false,
  prefs = { stars: [], theme: "auto", pinyin: true, grid: false, detail: false,
    exclude: { suffixes: [], folders: true } },
  state = { busy: true, count: 0, issues: [] };
let scope = "all",
  drive = "",
  opts = { path: false, case: false, regex: false },
  sort = "time",
  desc = true;
let manualSelection = "",
  id = 0,
  count = 0,
  selected = -1,
  cols = 1,
  step = 36,
  scale = 1,
  ready = false,
  waiting = true,
  composing = false;
let pages = new Map(),
  pending = new Set(),
  historyList = [],
  historyPos = -1,
  error = "",
  lastText = null,
  queryStart = 0,
  readonly = false,
  toastTimer;
const get = (i) => pages.get(Math.floor(i / 160) * 160)?.[i % 160];
const pathOf = (r) => r[1] + r[0];
function briefPath(p) {
  const pieces = p.split("\\").filter(Boolean);
  if (p.length < 35 || pieces.length < 4) return p;
  return pieces[0] + "\\…\\" + pieces.slice(-2).join("\\") + "\\";
}
const isStar = (r) => prefs.stars.length > 0 && prefs.stars.includes(pathOf(r));
const save = () => send("save", { prefs });
function toast(msg) {
  clearTimeout(toastTimer);
  $("toast").textContent = msg;
  $("toast").hidden = false;
  toastTimer = setTimeout(() => ($("toast").hidden = true), 2350);
}
function theme() {
  document.documentElement.classList.toggle(
    "dark",
    prefs.theme === "dark" ||
      (prefs.theme === "auto" && matchMedia("(prefers-color-scheme:dark)").matches),
  );
}
matchMedia("(prefers-color-scheme:dark)").onchange = theme;
function navigation() {
  let button = (n, label, idx = -1) =>
    `<button title="${esc(idx < 0 ? label : drives[idx])}" data-n="${n}" data-d="${idx}" class="${idx < 0 ? (n === scope && !drive ? "chosen" : "") : drive === drives[idx] ? "chosen" : ""}">${icon(n)}<span>${esc(label)}</span></button>`;
  let group = (name, keys) =>
    '<div class="group">' + name + "</div>" + keys.map((k) => button(k, labels[k])).join("");
  $("nav").innerHTML =
    group("资料库", ["all", "recent", "stars", "folder"]) +
    group("文件类型", ["doc", "image", "video", "music", "archive", "code", "app"]) +
    (readonly ? "" : '<div class="group">位置</div>') +
    drives.map((d, i) => button("drive", driveLabel(d), i)).join("");
  document.querySelector("h1").textContent = drive ? driveLabel(drive) : labels[scope];
  $("prev").disabled = historyPos <= 0;
  $("next").disabled = historyPos >= historyList.length - 1;
}
const driveLabel = (d) =>
  d.length === 3 ? "本地磁盘 (" + d.slice(0, 2) + ")" : d.split("\\").filter(Boolean).pop() || d;
function go(n, d = "", record = true) {
  if (record) {
    historyList.splice(historyPos + 1);
    historyList.push([n, d]);
    historyPos++;
  }
  scope = n;
  drive = d;
  navigation();
  query();
}
$("nav").onclick = (e) => {
  const b = e.target.closest("button");
  if (b) {
    go(+b.dataset.d < 0 ? b.dataset.n : "all", drives[+b.dataset.d] || "");
    dismissDrawer();
  }
};
function move(dir) {
  if (historyList[historyPos + dir]) go(...historyList[(historyPos += dir)], false);
}
$("prev").onclick = () => move(-1);
$("next").onclick = () => move(1);
const compact = matchMedia("(max-width: 700px)");
let manualMini = false;
function layoutSidebar() {
  const mini = compact.matches || manualMini;
  document.body.classList.toggle("mini", mini);
  const title = mini ? "展开侧栏" : "收起侧栏";
  $("collapse").title = title;
  $("collapse").setAttribute("aria-label", title);
  $("collapse").setAttribute("aria-expanded", String(!mini));
}
compact.addEventListener("change", () => {
  document.body.classList.remove("drawer");
  layoutSidebar();
});
$("collapse").onclick = () => {
  if (compact.matches) {
    const open = document.body.classList.toggle("drawer");
    $("collapse").title = open ? "收起侧栏" : "展开侧栏";
    $("collapse").setAttribute("aria-label", $("collapse").title);
    $("collapse").setAttribute("aria-expanded", String(open));
  } else {
    manualMini = !manualMini;
    layoutSidebar();
  }
};
function dismissDrawer() {
  if (document.body.classList.contains("drawer")) $("collapse").click();
}
layoutSidebar();
function header() {
  $("grid").classList.toggle("chosen", prefs.grid);
  $("list").classList.toggle("chosen", !prefs.grid);
  $("detail").classList.toggle("on", prefs.detail);
  $("grid").setAttribute("aria-pressed", String(prefs.grid));
  $("list").setAttribute("aria-pressed", String(!prefs.grid));
  $("detail").setAttribute("aria-pressed", String(prefs.detail));
  $("inspector").hidden = !prefs.detail;
  $("cols").hidden = prefs.grid;
  $("cols").innerHTML = [
    ["name", "名称"],
    ["path", "所在位置"],
    ["time", "修改日期"],
    ["size", "大小"],
  ]
    .map(
      ([k, n]) =>
        `<button data-sort="${k}" class="${sort === k ? "chosen" : ""}">${n}${sort === k ? icon(desc ? "down" : "up") : ""}</button>`,
    )
    .join("");
  const a = Object.keys(opts).filter((k) => opts[k]);
  $("filters").classList.toggle("on", !!a.length || !!prefs.exclude.suffixes.length);
  $("active").innerHTML = a
    .map((k) => `<button data-remove="${k}">${filterLabels[k]}${icon("close")}</button>`)
    .join("");
  searchControls();
}
function searchControls() {
  $("clear").hidden = !input.value;
  $("hint").hidden = !!input.value;
}
const filterLabels = { case: "区分大小写", path: "匹配完整路径", regex: "正则表达式" };
$("active").onclick = (e) => {
  const b = e.target.closest("button[data-remove]");
  if (b) {
    opts[b.dataset.remove] = false;
    query();
  }
};
$("cols").onclick = (e) => {
  const k = e.target.closest("button")?.dataset.sort;
  if (k) {
    desc = sort === k ? !desc : k === "time" || k === "size";
    sort = k;
    query();
  }
};
function query(typing = false) {
  if (!ready) return;
  lastText = input.value;
  queryStart = performance.now();
  pop.hidden = true;
  id++;
  waiting = true;
  error = "";
  selected = -1;
  manualSelection = "";
  count = 0;
  pages.clear();
  pending.clear();
  if (scrollOffset) {
    scrollBox.scrollTop = 0;
    scrollOffset = 0;
  }
  if (typing) searchControls();
  else header();
  // Keep the prior frame visible while waiting, but never act on stale results.
  $("latency").hidden = true;
  send("search", {
    id,
    text: input.value,
    mode: scope,
    drive,
    sort,
    desc,
    ...opts,
    pinyin: prefs.pinyin,
    exclude: prefs.exclude,
    stars: scope === "stars" ? prefs.stars : [],
  });
}
input.oncompositionstart = () => (composing = true);
input.oncompositionend = () => {
  composing = false;
  if (input.value !== lastText) query(true);
};
input.oninput = () => {
  if (!composing && input.value !== lastText) query(true);
};
function focus() {
  input.focus();
  input.select();
}
function clear() {
  input.value = "";
  focus();
  query();
}
$("clear").onclick = clear;
function request(i) {
  let start = Math.floor(i / 160) * 160;
  if (i < 0 || i >= count || pending.has(start) || pages.has(start)) return;
  pending.add(start);
  send("page", { id, row: start });
}
function receive(v) {
  switch (v.type) {
    case "init":
      readonly = !!v.readonly;
      version = v.version || version;
      if (v.status) state = v.status;
      drives = readonly ? [] : v.drives;
      hotkey = v.hotkey;
      if (v.prefs) {
        for (const k of ["grid", "detail", "pinyin"]) {
          if (typeof v.prefs[k] === "boolean") prefs[k] = v.prefs[k];
        }
        if (Array.isArray(v.prefs.exclude?.suffixes)) {
          prefs.exclude.suffixes = Array.from(new Set(v.prefs.exclude.suffixes
            .filter(x => typeof x === "string").flatMap(suffixTokens).filter(Boolean)));
          prefs.exclude.folders = v.prefs.exclude.folders !== false;
        }
        if (Array.isArray(v.prefs.stars)) prefs.stars = v.prefs.stars.filter(x => typeof x === "string");
        if (["auto", "light", "dark"].includes(v.prefs.theme)) prefs.theme = v.prefs.theme;
      }
      ready = true;
      theme();
      go("all");
      status();
      empty();
      focus();
      send("present");
      break;
    case "window":
      updateCaption(v);
      break;
    case "focus":
      focus();
      break;
    case "toast":
      toast(v.msg);
      break;
    case "status":
      state = v;
      status();
      if (!count) empty();
      break;
    case "error":
      if (id !== v.id) return;
      waiting = false;
      error = v.msg;
      count = 0;
      paint();
      break;
    case "page":
      if (v.id !== id) return;
      if (v.reset) {
        pages.clear();
        pending.clear();
      }
      waiting = false;
      count = v.count;
      selected = count ? Math.min(Math.max(selected, 0), count - 1) : -1;
      pages.set(v.start, v.rows);
      pending.delete(v.start);
      if (manualSelection && selected >= v.start && selected < v.start + v.rows.length) {
        let pos = v.rows.findIndex((row) => pathOf(row) === manualSelection);
        if (pos >= 0) selected = v.start + pos;
        else {
          manualSelection = "";
          selected = -1;
        }
      }
      if (pages.size > 12) pages.delete(pages.keys().next().value);
      paint();
      if (queryStart && v.reset) {
        const elapsed = performance.now() - queryStart;
        $("latency").textContent = elapsed.toFixed(1) + " ms";
        $("latency").hidden = !input.value;
        queryStart = 0;
      }
      break;
  }
}
function status() {
  const progress = $("progress");
  const problem = !!state.issues.length;
  const opening = state.restoring || (readonly && state.busy);
  progress.className = problem ? "warn" : opening || state.busy ? "busy" : "";
  progress.textContent = problem ? "索引提示" :
    opening ? (readonly ? "打开清单…" : "读取索引…") :
    state.upgrading ? "升级索引中…" :
    state.busy && !state.cache ? (state.scanned ? "已收录 " + fmt(state.scanned) + " 项" : "首次建库…") :
    (readonly ? "离线清单 " : "已索引 ") + fmt(state.count) + " 项";
  progress.title = state.upgrading ? "正在核对文件属性，完成后将保存新版索引" : state.checking ? "正在后台同步离线变化，点击查看索引状态" :
    state.building ? "正在后台优化搜索，点击查看索引状态" : "查看索引状态";
  $("refresh").disabled = !!(state.busy || state.restoring);
  $("total").hidden = !count && !!(opening || state.busy || waiting);
}
function empty() {
  $("empty").hidden = count > 0;
  if (count) return;
  let msg = error
    ? ["检查搜索条件", error]
    : state.restoring || (readonly && state.busy)
      ? [readonly ? "正在打开文件清单" : "正在读取本地索引", "可以先输入关键词"]
    : state.busy && !state.cache
      ? [state.upgrading ? "正在升级索引" : "首次建立索引", "可以先输入关键词，结果将陆续出现。"]
    : waiting
      ? ["正在搜索…", "正在匹配文件名和路径。"]
      : scope === "stars" && !input.value && !prefs.stars.length
        ? ["尚无收藏", "右键点击结果，选择“加入收藏”。"]
        : ["没有匹配的项目", prefs.exclude.suffixes.length
            ? "试试其他关键词，或在「筛选」中调整「排除文件后缀」。"
            : "试试其他关键词、文件类型或搜索范围。"];
  $("empty").innerHTML =
    icon(error ? "info" : scope === "stars" ? "stars" : "search") +
    "<b>" +
    msg[0] +
    "</b><span>" +
    esc(msg[1]) +
    "</span>";
}
// Keep the visible rows and their icon nodes alive between searches.
// Measure the viewport on resize, not after every DOM write.
let viewportHeight = 0, scrollOffset = 0, showingTiles = false;
const rows = [], iconTemplates = new Map();
function updateRow(slot, i, r, top) {
  let row = rows[slot];
  if (!row) {
    const el = document.createElement("div");
    el.innerHTML = '<span class="filename"><span class="label"></span><i class="markStar" hidden>' +
      icon("stars") + '</i></span><span></span><span></span><span class="num"></span>';
    const [file, path, modified, size] = el.children;
    // Reuse text nodes between results, including while typing a prefix.
    const text = (cell) => cell.appendChild(document.createTextNode(""));
    row = { el, file, label: text(file.firstChild), star: file.lastChild,
      path: text(path), modified: text(modified), size: text(size) };
    rows.push(row);
  }
  const el = row.el;
  const cls = "row cols" + (i % 2 ? " zebra" : "") + (i === selected ? " selected" : "");
  if (el.className !== cls) el.className = cls;
  if (row.index !== i) {
    el.dataset.i = i;
    row.index = i;
  }
  if (row.top !== top) {
    el.style.top = top + "px";
    row.top = top;
  }
  const hideStar = !isStar(r);
  if (row.star.hidden !== hideStar) row.star.hidden = hideStar;
  if (row.value !== r) {
    const [name, path, kind, size, time] = r;
    const key = fileIconKey(r);
    if (key !== row.key) {
      let template = iconTemplates.get(key);
      if (!template) {
        const holder = document.createElement("template");
        holder.innerHTML = fileIcon(r);
        template = holder.content.firstElementChild;
        if (iconTemplates.size >= 192) iconTemplates.clear();
        iconTemplates.set(key, template);
      }
      const svg = template.cloneNode(true);
      if (row.svg) row.svg.replaceWith(svg);
      else row.file.prepend(svg);
      row.svg = svg;
      row.key = key;
    }
    const prev = row.value;
    if (prev?.[0] !== name || prev?.[1] !== path) el.title = path + name;
    if (prev?.[0] !== name) row.label.data = name;
    if (prev?.[1] !== path) row.path.data = briefPath(path);
    if (prev?.[4] !== time) row.modified.data = date(time);
    if (prev?.[2] !== kind || prev?.[3] !== size)
      row.size.data = kind === "folder" ? "—" : bytes(size);
    row.value = r;
  }
  if (el.parentNode !== space) space.append(el);
}
function paint() {
  if (!viewportHeight) viewportHeight = scrollBox.clientHeight;
  cols = prefs.grid ? Math.max(1, Math.floor(space.clientWidth / 116)) : 1;
  step = prefs.grid ? 120 : 36;
  const height = Math.ceil(count / cols) * step;
  const viewport = Math.max(0, viewportHeight - 10);
  scale = Math.max(1, (height - viewport) / (15000000 - viewport));
  space.style.height = Math.min(15000000, height) + "px";
  const position = Math.min(scrollOffset, Math.max(0, Math.min(height, 15000000) - viewport));
  const start = Math.max(0, Math.floor((position * scale) / step) - 2) * cols;
  const end = Math.min(count, start + (Math.ceil(viewportHeight / step) + 6) * cols);
  if (prefs.grid !== showingTiles) {
    space.replaceChildren();
    showingTiles = prefs.grid;
  }
  let html = "", used = 0;
  for (let i = start; i < end; i++) {
    const r = get(i);
    if (!r) {
      request(i);
      continue;
    }
    const top = Math.floor(i / cols) * step - Math.round(position * (scale - 1));
    if (!prefs.grid) {
      updateRow(used++, i, r, top);
      continue;
    }
    const style = `top:${top}px;width:${100 / cols}%;left:${((i % cols) * 100) / cols}%`;
    html += `<div data-i="${i}" class="tile${i === selected ? " selected" : ""}" style="${style}" title="${esc(pathOf(r))}">${fileIcon(r)}<span class="label">${esc(r[0])}</span></div>`;
  }
  if (prefs.grid) space.innerHTML = html;
  else while (space.childElementCount > used) space.lastElementChild.remove();
  $("total").textContent = fmt(count) + " 个项目";
  $("total").hidden = !count && !!(state.restoring || state.busy || waiting);
  empty();
  updateSelection();
}
function updateSelection() {
  let r = get(selected);
  $("crumb").textContent = r ? briefPath(r[1]) + r[0] : "";
  $("crumb").title = r ? pathOf(r) : "";
  if (!prefs.detail) return;
  $("inspector").innerHTML = !r
    ? ""
    : fileIcon(r) +
      "<b>" +
      esc(r[0]) +
      "</b>" +
      [
        ["种类", labels[r[2]]],
        ["大小", r[2] === "folder" ? "—" : bytes(r[3])],
        ["修改日期", date(r[4])],
        ["所在位置", esc(r[1])],
      ]
        .map(([k, v]) => "<small>" + k + "</small><p>" + v + "</p>")
        .join("") +
      `<div class="pair"><button class="primary" data-act="open">打开</button><button class="flat" data-act="reveal">定位</button></div>`;
}
let raf;
scrollBox.onscroll = () => {
  scrollOffset = scrollBox.scrollTop;
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(paint);
  pop.hidden = true;
};
new ResizeObserver(() => {
  viewportHeight = scrollBox.clientHeight;
  scrollOffset = scrollBox.scrollTop;
  paint();
}).observe(scrollBox);
function select(n, jump = true) {
  if (!count || waiting) return;
  selected = Math.max(0, Math.min(n, count - 1));
  let top = (Math.floor(selected / cols) * step) / scale;
  if (jump) {
    if (top < scrollBox.scrollTop) scrollBox.scrollTop = Math.floor(top);
    else if (top + step / scale > scrollBox.scrollTop + (scrollBox.clientHeight - 10) / scale)
      scrollBox.scrollTop = Math.ceil(top + (step - scrollBox.clientHeight + 10) / scale);
  }
  space.querySelector(".selected")?.classList.remove("selected");
  space.querySelector('[data-i="' + selected + '"]')?.classList.add("selected");
  request(selected);
  manualSelection = get(selected) ? pathOf(get(selected)) : "";
  updateSelection();
}
function view(grid) {
  prefs.grid = grid;
  header();
  paint();
  select(selected);
  save();
}
function inspect() {
  prefs.detail = !prefs.detail;
  header();
  paint();
  select(selected);
  save();
}
$("list").onclick = () => view(false);
$("grid").onclick = () => view(true);
$("detail").onclick = inspect;

function act(verb) {
  pop.hidden = true;
  const r = get(selected);
  if (!r || waiting || composing || (manualSelection && manualSelection !== pathOf(r))) return;
  const path = pathOf(r);
  if (verb === "star") {
    const was = isStar(r);
    prefs.stars = was ? prefs.stars.filter((p) => p !== path) : [...prefs.stars, path];
    save();
    toast(was ? "已移出收藏" : "已加入收藏");
    if (scope === "stars") query();
    else paint();
  }
  if (verb === "info") inspect();
  if (verb === "copy" || verb === "name") {
    const box = document.createElement("textarea");
    box.value = verb === "copy" ? path : r[0];
    box.style.cssText = "position:fixed;left:-9999px";
    document.body.append(box);
    box.select();
    let ok = document.execCommand("copy");
    box.remove();
    toast(ok ? "已复制到剪贴板" : "复制失败");
  }
  if (verb === "reveal" || verb === "open") send(verb, { id, row: selected, path });
}
space.onmousedown = (e) => {
  let el = e.target.closest("[data-i]");
  if (el) {
    scrollBox.focus({ preventScroll: true });
    select(+el.dataset.i, false);
  }
};
space.ondblclick = (e) => {
  if (e.target.closest("[data-i]")) act("open");
};
$("inspector").onclick = (e) => act(e.target.closest("button")?.dataset.act);
function menu(x, y, html, cb) {
  pop.innerHTML = html;
  pop.hidden = false;
  pop.style.left = Math.max(6, Math.min(x, innerWidth - pop.offsetWidth - 9)) + "px";
  pop.style.top = Math.max(6, Math.min(y, innerHeight - pop.offsetHeight - 9)) + "px";
  pop.onclick = (e) => {
    let key = e.target.closest("button")?.dataset.key;
    if (key) {
      pop.hidden = true;
      cb(key);
    }
  };
}
const item = (k, i, n, hot = "") =>
  `<button data-key="${k}">${icon(i)}${n}<small>${hot}</small></button>`;
space.oncontextmenu = (e) => {
  e.preventDefault();
  if (waiting) return;
  let el = e.target.closest("[data-i]");
  if (!el || !get(+el.dataset.i)) return;
  select(+el.dataset.i, false);
  menu(
    e.clientX,
    e.clientY,
    item("open", "open", "打开", "Enter") +
      item("reveal", "folder", "在资源管理器中显示", "Ctrl ↵") +
      "<hr>" +
      item("copy", "copy", "复制完整路径", "Ctrl ⇧ C") +
      item("name", "doc", "复制名称") +
      "<hr>" +
      item("star", "stars", isStar(get(selected)) ? "移出收藏" : "加入收藏", "Ctrl D") +
      item("info", "info", prefs.detail ? "隐藏信息" : "显示信息", "空格"),
    act,
  );
};
$("filters").onclick = () => {
  let b = $("filters").getBoundingClientRect();
  menu(
    b.right - 215,
    b.bottom + 6,
    '<div class="group">匹配方式</div>' +
      Object.keys(opts)
        .map((k) => item(k, opts[k] ? "check" : "none", filterLabels[k]))
        .join("") +
      "<hr>" +
      item("exclude", "exclude", "排除文件后缀…", prefs.exclude.suffixes.length || "") +
      item("reset", "refresh", "重置本次筛选"),
    (k) => {
      if (k === "exclude") return exclusions();
      if (k === "reset") {
        opts = { path: false, case: false, regex: false };
        go("all");
      } else {
        opts[k] = !opts[k];
        query();
      }
      input.focus();
    },
  );
};
document.addEventListener(
  "mousedown",
  (e) => {
    if (!pop.contains(e.target)) pop.hidden = true;
  },
  true,
);
function dialog(title, body) {
  dismissDrawer();
  pop.hidden = true;
  hideSnap();
  modal.innerHTML = `<button class="small" aria-label="关闭" id="dismiss">${icon("close")}</button><h2>${title}</h2>${body}`;
  $("dismiss").onclick = () => modal.close();
  modal.showModal();
}
modal.onclick = (e) => {
  if (e.target === modal) {
    const r = modal.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
      modal.close();
  }
};
function suffixTokens(value) {
  return value.split(/[\s,;，；、]+/u).filter(Boolean).map((token) => {
    const part = token.replace(/^(?:\*?\.)?/, "").toLowerCase();
    if (!part || part.length > 254 || part.startsWith(".") || part.endsWith(".") ||
        /[\x00-\x1f<>:"/\\|?*]/u.test(part)) return null;
    return "." + part;
  });
}
function suffixSummary() {
  const list = prefs.exclude.suffixes;
  return list.length > 2 ? list[0] + " 等 " + list.length + " 种" : list.join("、");
}

function exclusions() {
  const draft = new Set(prefs.exclude.suffixes);
  dialog("排除文件后缀", `
    <form id="suffix-form">
      <div class="suffix-entry">
        <input id="suffix-input" type="text" placeholder="例如 .git、.tmp、.log" spellcheck="false"
          aria-label="要排除的文件后缀" aria-describedby="suffix-tip" autocomplete="off" maxlength="4096">
        <button id="suffix-add" class="flat" type="submit">添加</button>
      </div>
      <p id="suffix-tip">可输入多个后缀，用空格或逗号分隔。匹配不区分大小写。</p>
      <div id="suffix-error" role="alert" hidden></div>
      <div id="suffix-list" aria-label="已选后缀" aria-live="polite"></div>
      <label class="pair" id="suffix-folders-label">同时隐藏同后缀的文件夹及其内容
        <input type="checkbox" id="suffix-folders">
      </label>
      <p id="suffix-note"></p>
      <div class="suffix-actions">
        <button type="button" id="suffix-clear">清空</button>
        <button type="button" class="flat" id="suffix-cancel">取消</button>
        <button type="button" class="primary" id="suffix-apply">完成</button>
      </div>
    </form>`);
  const field = $("suffix-input"), list = $("suffix-list"), folders = $("suffix-folders"),
    errorBox = $("suffix-error");
  folders.checked = prefs.exclude.folders;
  function hint() {
    $("suffix-note").textContent = folders.checked
      ? "例如，.git 会隐藏项目中的 .git 目录，保留 .gitignore 文件。"
      : "仅隐藏匹配的文件。文件夹和其中的其他文件仍会显示。";
  }
  function validate() {
    const bad = suffixTokens(field.value).includes(null);
    errorBox.hidden = !bad;
    errorBox.textContent = bad ? "请输入有效的后缀，例如 .git 或 .tar.gz。请勿输入路径。" : "";
    field.setAttribute("aria-invalid", String(bad));
    $("suffix-add").disabled = !field.value.trim() || bad;
    $("suffix-clear").disabled = !draft.size && !field.value;
    return !bad;
  }
  function render() {
    list.innerHTML = Array.from(draft, (s) =>
      `<button type="button" data-suffix="${esc(s)}" aria-label="移除 ${esc(s)}" title="移除 ${esc(s)}"><span>${esc(s)}</span>${icon("close")}</button>`,
    ).join("");
    list.hidden = !draft.size;
    validate();
  }
  function add() {
    if (!validate()) {
      field.focus();
      return false;
    }
    for (const s of suffixTokens(field.value)) draft.add(s);
    field.value = "";
    render();
    list.scrollTop = list.scrollHeight;
    return true;
  }
  $("suffix-form").onsubmit = (e) => {
    e.preventDefault();
    if (add()) field.focus();
  };
  field.oninput = validate;
  list.onclick = (e) => {
    const key = e.target.closest("button")?.dataset.suffix;
    if (key && draft.delete(key)) {
      render();
      field.focus();
    }
  };
  folders.onchange = hint;
  $("suffix-clear").onclick = () => {
    draft.clear();
    field.value = "";
    render();
    field.focus();
  };
  $("suffix-cancel").onclick = () => modal.close();
  $("suffix-apply").onclick = () => {
    if (!add()) return;
    prefs.exclude = {suffixes: Array.from(draft), folders: folders.checked};
    modal.close();
    save();
    query();
    input.focus();
  };
  hint();
  render();
  field.focus();
}
function settings() {
  dialog(
    "偏好设置",
    `<label class="pair">外观<select id="appearance"><option value="auto">跟随系统</option><option value="light">浅色</option><option value="dark">深色</option></select></label>
 <label class="pair">拼音及首字母匹配<input id="py" type="checkbox"></label>
 <p>输入至少两个英文字母，例如用 baogao 或 bg 搜索“报告”。</p><hr>
 <button id="edit-exclusions">排除文件后缀<span>${esc(suffixSummary()) || "未设置"}</span>${icon("next")}</button><hr>
 <div class="pair">全局唤起<kbd>${hotkey ? "Ctrl + Alt + Space" : "快捷键不可用"}</kbd></div>
 <p>悬停最大化按钮可选择贴靠布局。最小化后可点击托盘图标恢复窗口。</p><hr>
 <div class="pair"><span class="identity"><i aria-hidden="true">${$("brand").innerHTML.replace(/(id="|url\(#)/g, "$1about-")}</i>关于 Focus</span><span>${esc(version)}</span></div>
 <p>文件名索引、设置和收藏仅保存在本机。按 F1 查看搜索语法及快捷键。</p>`,
  );
  $("edit-exclusions").onclick = exclusions;
  $("appearance").value = prefs.theme;
  $("appearance").onchange = (e) => {
    prefs.theme = e.target.value;
    theme();
    save();
  };
  $("py").checked = prefs.pinyin;
  $("py").onchange = (e) => {
    prefs.pinyin = e.target.checked;
    save();
    query();
  };
}
function help() {
  const samples = [
    ["报告 2026", "同时包含两个词"],
    ["*.pdf | *.docx", "任意一种扩展名"],
    ["ext:jpg;png !截图", "排除包含“截图”的图片"],
    ["!ext:git;tmp", "本次搜索排除两种文件后缀"],
    ["file: size:>50mb", "大于 50 MB 的文件"],
    ["folder: 项目", "名称中包含“项目”的目录"],
    ['"Program Files"', "用引号保留空格"],
    ["D:\\ ext:zip", "特定磁盘内的压缩包"],
    ["regex:^IMG_\\d+", "正则匹配相机照片"],
  ];
  dialog(
    "搜索语法",
    "<p>点击示例可直接搜索全部项目。</p>" +
      samples
        .map(
          ([s, d], i) => `<button class="sample" data-example="${i}"><code>${esc(s)}</code>${d}</button>`,
        )
        .join("") +
      "<hr><p>Ctrl R 刷新当前列表，Ctrl F 聚焦搜索框，↑ ↓ 选择结果，Enter 打开，Ctrl Enter 定位，Ctrl Shift C 复制路径。列表获得焦点时，按空格显示信息。Esc 清空搜索。</p>",
  );
  modal.querySelectorAll(".sample").forEach(
    (b) =>
      (b.onclick = () => {
        input.value = samples[+b.dataset.example][0];
        opts = { case: false, path: false, regex: false };
        modal.close();
        go("all");
        focus();
      }),
  );
}
function rebuild() {
  if (!state.busy && !state.restoring) {
    send("refresh");
    toast("正在重新扫描，原有结果仍可搜索");
  }
}
function indexInfo() {
  dialog(
    "索引状态",
    `<p>${state.restoring ? "正在读取上次保存的索引" : state.upgrading ? "正在升级旧版索引" : state.busy ? (readonly ? "正在打开文件清单" : "正在扫描") : state.checking ? "正在后台同步离线变化" : state.cache ? "已载入本地索引" : "扫描完成"}，当前可搜索 ${fmt(state.count)} 个项目。</p><hr>
 ${state.upgrading ? "<p>可以继续搜索。请在首次升级完成后再退出，以便保存新版索引。</p>" : ""}
 <div class="pair">搜索范围</div><p>${readonly ? "只读 EFU 文件清单" : drives.map(esc).join("<br>")}</p>
   <p>${state.accelerated ? "文件名快速索引已启用。" : state.building ? "正在创建文件名索引。" : "索引准备中。"}</p>
 <p>仅收录文件和文件夹的名称、路径、大小及修改时间。跳过无权限的目录、回收站及目录链接内的内容。</p>
 <p>上次扫描中无法读取的目录数为 ${fmt(state.skipped)}。${state.issues.map(esc).join(" ")}</p>
 <button class="primary" id="rebuild" ${state.busy || state.restoring ? "disabled" : ""}>重新建立索引</button>`,
  );
  $("rebuild").onclick = () => {
    modal.close();
    rebuild();
  };
}
$("options").onclick = settings;
$("help").onclick = help;
$("refresh").onclick = rebuild;
$("progress").onclick = indexInfo;
document.addEventListener("keydown", (e) => {
  if (composing || e.isComposing || modal.open) return;
  let k = e.key.toLowerCase(),
    c = e.ctrlKey;
  if (e.altKey && e.code === "Space") systemMenu(10, 43);
  else if (e.target.closest("button") && (k === "enter" || k === " ")) return;
  else if (k === "escape") {
    if (!fly.hidden) {
      hideSnap();
      $("max").focus();
    } else if (document.body.classList.contains("drawer")) dismissDrawer();
    else if (!pop.hidden) pop.hidden = true;
    else if (input.value) clear();
    else if (prefs.detail) inspect();
    else focus();
  } else if (c && (k === "f" || k === "l")) focus();
  else if (c && k === "r") query();
  else if (c && k === "d") act("star");
  else if (c && k === "c" && (e.shiftKey || document.activeElement !== input)) act("copy");
  else if (c && k === ",") settings();
  else if (c && ["1", "2"].includes(k)) view(k === "2");
  else if (k === "f1") help();
  else if (k === "f5") rebuild();
  else if (k === "enter") act(c ? "reveal" : "open");
  else if (e.altKey && ["arrowleft", "arrowright"].includes(k)) move(k === "arrowright" ? 1 : -1);
  else if (k === "arrowdown" || k === "arrowup") {
    scrollBox.focus({ preventScroll: true });
    select(selected + (k === "arrowdown" ? cols : -cols));
  } else if (k === "pageup" || k === "pagedown")
    select(
      selected +
        Math.max(1, Math.floor(scrollBox.clientHeight / step)) * cols * (k === "pageup" ? -1 : 1),
    );
  else if (document.activeElement !== input) {
    if (k === " ") inspect();
    else if (k === "home" || k === "end") select(k === "home" ? 0 : count - 1);
    else if (prefs.grid && (k === "arrowleft" || k === "arrowright"))
      select(selected + (k === "arrowleft" ? -1 : 1));
    else if (!c && !e.altKey && e.key.length === 1) {
      focus();
      return;
    } else return;
  } else return;
  e.preventDefault();
});
// The host owns actual window geometry. Never guess the maximize state from screen size.
const fly = $("snap");
let snapTimer, maximized = false;
function hideSnap() {
  clearTimeout(snapTimer);
  snapTimer = 0;
  fly.hidden = true;
  $("max").setAttribute("aria-expanded", "false");
}
function showSnap() {
  clearTimeout(snapTimer);
  snapTimer = 0;
  if (modal.open) return;
  pop.hidden = true;
  fly.hidden = false;
  $("max").setAttribute("aria-expanded", "true");
}
function delayHide() {
  clearTimeout(snapTimer);
  snapTimer = setTimeout(hideSnap, 170);
}
function updateCaption(v) {
  // A native resize can arrive after the next hover has already started.
  // Keep that pending hover, but dismiss any menu from the old window.
  if (!fly.hidden) hideSnap();
  maximized = v.maximized;
  const expanded = maximized || v.snapped;
  document.body.classList.toggle("expanded", expanded);
  document.body.classList.toggle("maximized", maximized);
  $("max").setAttribute("aria-label", expanded ? "还原" : "最大化");
  pop.hidden = true;
}

$("max").onmouseenter = () => {
  clearTimeout(snapTimer);
  snapTimer = setTimeout(showSnap, 460);
};
// WebView may keep the same hovered node when the window moves under it.
$("max").onmousemove = (e) => {
  if (!e.buttons && !snapTimer && fly.hidden) snapTimer = setTimeout(showSnap, 460);
};
$("max").onmouseleave = delayHide;
$("max").onkeydown = (e) => {
  if (e.key !== "ArrowDown") return;
  e.preventDefault();
  e.stopPropagation();
  showSnap();
  fly.querySelector("button").focus();
};
fly.onmouseenter = () => clearTimeout(snapTimer);
fly.onmouseleave = delayHide;
fly.onfocusout = (e) => { if (!fly.contains(e.relatedTarget)) hideSnap(); };
window.addEventListener("blur", hideSnap);
document.addEventListener("pointerdown", (e) => {
  if (!fly.contains(e.target)) hideSnap();
}, true);

// Position in sixths of the work area, shared with window::snap in Rust.
for (const widths of [[3, 3], [4, 2], [2, 4], [2, 2, 2]]) {
  const row = document.createElement("div");
  let left = 0;
  for (const width of widths) {
    const zone = document.createElement("button");
    const slot = left * 10 + width;
    zone.style.flex = width;
    const side = !left ? "左侧" : left + width === 6 ? "右侧" : "中间";
    zone.title = "贴靠窗口 · " + side + " " + Math.round(width * 100 / 6) + "%";
    zone.setAttribute("aria-label", zone.title);
    zone.onclick = () => {
      hideSnap();
      send("snap", {row: slot});
      input.focus();
    };
    row.append(zone);
    left += width;
  }
  fly.append(row);
}

function systemMenu(x, y) {
  hideSnap();
  menu(x, y,
    item("restore", "restoreWin", "还原") +
    item("min", "minus", "最小化") +
    item("full", "square", "最大化") + "<hr>" +
    item("close", "close", "关闭", "Alt + F4"), (key) => send(key));
  pop.querySelector("[data-key=restore]").disabled = !document.body.classList.contains("expanded");
  pop.querySelector("[data-key=full]").disabled = maximized;
}
$("sysmenu").onclick = () => systemMenu(10, $("sysmenu").getBoundingClientRect().bottom + 5);
$("sysmenu").ondblclick = () => send("close");
$("more").onclick = () => {
  const r = $("more").getBoundingClientRect();
  menu(r.right - 205, r.bottom + 4,
    item("prev", "back", "后退", "Alt + ←") + item("next", "next", "前进", "Alt + →") + "<hr>" +
    item("list", "list", "列表视图", "Ctrl + 1") + item("grid", "grid", "图标视图", "Ctrl + 2") +
    item("detail", "pane", prefs.detail ? "隐藏详情" : "显示详情", "空格") +
    item("help", "help", "搜索语法", "F1"), (key) => $(key).click());
  for (const key of ["prev", "next"]) pop.querySelector('[data-key="' + key + '"]').disabled = $(key).disabled;
};
document.querySelectorAll("header [title]").forEach((el) => {
  if (!el.hasAttribute("aria-label")) el.setAttribute("aria-label", el.title);
});
document.querySelectorAll("[data-cmd]").forEach((b) => (b.onclick = () => {
  hideSnap();
  send(b.dataset.cmd);
}));

for (const area of document.querySelectorAll(".drag")) {
  let down;
  area.oncontextmenu = (e) => {
    e.preventDefault();
    if (!e.target.closest("button")) systemMenu(e.clientX, e.clientY);
  };
  area.ondblclick = (e) => {
    if (!e.target.closest("button")) send("max");
  };
  // Wait for a real drag so a double-click isn't consumed by the native move loop.
  area.onpointerdown = (e) => {
    if (e.button !== 0 || e.target.closest("button")) return;
    area.setPointerCapture(e.pointerId);
    down = [e.clientX, e.clientY];
  };
  area.onpointermove = (e) => {
    if (!down || !(e.buttons & 1) || !area.hasPointerCapture(e.pointerId)) return;
    if (Math.max(Math.abs(e.clientX - down[0]), Math.abs(e.clientY - down[1])) < 3) return;
    down = null;
    area.releasePointerCapture(e.pointerId);
    send("move");
  };
  area.onlostpointercapture = () => { down = null; };
}
["w", "e", "n", "nw", "ne", "s", "sw", "se"].forEach((side, i) => {
  let edge = document.createElement("div");
  edge.className = "edge edge-" + side;
  edge.style.cursor = side + "-resize";
  let corner = side.length === 2;
  for (const [k, p] of Object.entries({ n: "top", s: "bottom", e: "right", w: "left" }))
    if (side.includes(k)) edge.style[p] = "0";
  if (corner) edge.style.width = edge.style.height = "7px";
  else if (i <= 1) {
    edge.style.width = "4px";
    edge.style.top = edge.style.bottom = "6px";
  } else {
    edge.style.height = "4px";
    edge.style.left = edge.style.right = "6px";
  }
  edge.onmousedown = () => send("resize", { row: i + 10 });
  document.body.append(edge);
});
channels?.addEventListener("message", (e) => receive(e.data));
send("init");
