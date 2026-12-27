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
  back: "M15 5 8 12l7 7",
  next: "m9 5 7 7-7 7",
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
  matchCase: "M2 18 7 5l5 13M4 13h6M21 18v-5q0-4-6-2m6 3q-7-1-7 2 0 3 5 2l2-1",
  regex: "M5 17h.5M15 4v12m-5.2-9L20 13m0-6-10.2 6",
};
$("icons").innerHTML =
  Object.entries(symbols)
    .map(([id, d]) => `<symbol id="i-${id}" viewBox="0 0 24 24"><path d="${d}"/></symbol>`)
    .join("");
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
// Use one folded sheet and a distinct mark for each file family, at any DPI.
const marks = {
  doc: "M8.2 11.5h7.6m-7.6 3h7.6m-7.6 3h4.2",
  pdf: "M7.1 17.5q4-4.8 4.6-8.5 0 6.1 5.6 7.2-5.6-2.1-10.2 1.3Z",
  sheet: "M8 10.8h8v7H8ZM8 14.2h8M11.3 11v6.5",
  slide: "M7.6 10.4h8.8v6.2H7.6ZM12 16.6v2.1m-1.8 0h3.6",
  image: "m7.1 17 3.4-4.1 2.4 2.7 1.9-2.1 2.3 3.5zM14.2 10.6h.2",
  video: "M10 10.5v7.4l6-3.7Z",
  music: "M11 16.5v-5.8l4.4-1v2.5L11 13m0 3.5a2 1.65 0 1 1-4 0 2 1.65 0 1 1 4 0",
  archive: "M10 5h1.1m0 2.6h1.1m-2.2 2.6h1.1m0 2.6h1.1M9.6 15.4h3.1v3.1H9.6Z",
  code: "m9.6 11.4-2.8 2.8L9.6 17m4.8-5.6 2.8 2.8-2.8 2.8",
  app: "M8 10.5h3v3H8zm5 0h3v3h-3zM8 15.5h3v3H8zm5 0h3v3h-3z",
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
  const body = key === "folder"
    ? '<path fill="currentColor" d="M1 6.5A2.5 2.5 0 0 1 3.5 4h5.2c1.5 0 2.1 2.4 3.8 2.4h8A2.5 2.5 0 0 1 23 9v8.8a2.5 2.5 0 0 1-2.5 2.5h-17A2.5 2.5 0 0 1 1 17.8Z"/>' +
      '<path fill="white" opacity=".35" d="M1 11V6.5A2.5 2.5 0 0 1 3.5 4h5.2c1.5 0 2.1 2.4 3.8 2.4h8A2.5 2.5 0 0 1 23 9v2a2 2 0 0 0-2-2H3a2 2 0 0 0-2 2Z"/>'
    : '<path fill="currentColor" fill-opacity=".09" stroke="currentColor" stroke-opacity=".8" stroke-width="1.35" stroke-linejoin="round" d="M6 2h8l5.5 5.5V20q0 2-2 2H6q-2 0-2-2V4q0-2 2-2Z"/>' +
      '<path fill="currentColor" opacity=".65" d="M13.5 2v4.3q0 1.7 1.7 1.7h4.3Z"/>' +
      `<path fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" d="${marks[key] || ""}"/>`;
  return `<svg viewBox="0 0 24 24" class="fileicon f-${key}" aria-hidden="true">${body}</svg>`;
}

let version = "0.5.0",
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
  selectionPending = false,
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
  const notice = modal.open ? $("dialog-notice") : $("toast");
  $("toast").hidden = true;
  notice.textContent = msg;
  notice.hidden = false;
  toastTimer = setTimeout(() => (notice.hidden = true), 3500);
}
function theme() {
  document.documentElement.classList.toggle(
    "dark",
    prefs.theme === "dark" ||
      (prefs.theme === "auto" && matchMedia("(prefers-color-scheme:dark)").matches),
  );
}
matchMedia("(prefers-color-scheme:dark)").onchange = theme;
const folded = new Set();
function navigation() {
  const button = (n, label, idx = -1) => {
    const current = idx < 0 ? n === scope && !drive : drive === drives[idx];
    const letter = idx >= 0 && /^[a-z]:\\$/i.test(drives[idx]) ? drives[idx].slice(0, 2) : "";
    return `<button title="${esc(idx < 0 ? label : drives[idx])}" aria-label="${esc(label)}" data-n="${n}" data-d="${idx}"
      ${letter ? `data-letter="${letter}"` : ""} ${current ? 'class="chosen" aria-current="true"' : ""}>${icon(n)}<span>${esc(label)}</span></button>`;
  };
  const list = (keys) => keys.map((k) => button(k, labels[k])).join("");
  const types = ["doc", "image", "video", "music", "archive", "code", "app"];
  const group = (id, label, items, active) => {
    if (active) folded.delete(id);
    return `<button class="group" aria-controls="${id}" aria-expanded="${!folded.has(id)}">${label}${icon("down")}</button>
      <div class="navItems" id="${id}">${items}</div>`;
  };
  $("nav").innerHTML =
    list(["all", "recent", "stars", "folder"]) +
    group("types", "文件类型", list(types), types.includes(scope)) +
    (drives.length ? group("locations", "位置", drives.map((d, i) => button("drive", driveLabel(d), i)).join(""), drive) : "");
  const name = drive ? driveLabel(drive) : labels[scope];
  $("scope").textContent = name;
  $("scope").title = drive || name;
  input.placeholder = !drive && scope === "all" ? "搜索文件或文件夹" : "在“" + name + "”中搜索";
  input.setAttribute("aria-label", "搜索 · " + name);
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
  if (!b) return;
  if (b.classList.contains("group")) {
    const section = b.getAttribute("aria-controls");
    if (folded.has(section)) folded.delete(section);
    else folded.add(section);
    b.setAttribute("aria-expanded", String(!folded.has(section)));
    return;
  }
  go(+b.dataset.d < 0 ? b.dataset.n : "all", drives[+b.dataset.d] || "");
  dismissDrawer();
  input.focus();
};
function move(dir) {
  if (historyList[historyPos + dir]) go(...historyList[(historyPos += dir)], false);
}
$("prev").onclick = () => move(-1);
$("next").onclick = () => move(1);
const compact = matchMedia("(max-width: 715px)");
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
  const excluded = prefs.exclude.suffixes.length;
  $("filters").classList.toggle("on", !!a.length);
  $("filters").classList.toggle("has-rules", !!excluded);
  $("filters").title = excluded ? "筛选 · 已排除 " + excluded + " 种后缀" : "筛选";
  $("filters").setAttribute("aria-label", $("filters").title);
  $("active").innerHTML = a
    .map((k) => `<button data-remove="${k}" title="移除${filterLabels[k]}" aria-label="移除${filterLabels[k]}">
        <span>${filterLabels[k]}</span><span class="short">${shortFilters[k]}</span>${icon("close")}</button>`)
    .join("");
  searchControls();
}
function searchControls() {
  const filled = !!input.value;
  if ($("clear").hidden === filled) $("clear").hidden = !filled;
  if ($("hint").hidden !== filled) $("hint").hidden = filled;
}
const filterLabels = { case: "区分大小写", path: "匹配完整路径", regex: "正则表达式" };
const shortFilters = { case: "大小写", path: "路径", regex: "正则" };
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
  closeMenu();
  id++;
  waiting = true;
  error = "";
  selected = -1;
  manualSelection = "";
  selectionPending = false;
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
input.addEventListener("compositionstart", () => {
  composing = true;
});
input.addEventListener("compositionend", () => {
  composing = false;
  if (input.value !== lastText) query(true);
});
input.addEventListener("input", (e) => {
  if (!composing && !e.isComposing && input.value !== lastText) query(true);
});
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
$("searchbox").onclick = (e) => {
  if (!e.target.closest("button, input")) input.focus();
};
function request(i) {
  let start = Math.floor(i / 160) * 160;
  if (i < 0 || i >= count || pending.has(start) || pages.has(start)) return;
  pending.add(start);
  send("page", { id, row: start });
}
// The search engine includes parser diagnostics and the original expression.
// Only show an actionable reason in the results pane.
function searchError(message) {
  if (typeof message !== "string") return "未能完成搜索，请稍后重试。";
  if (message.startsWith("正则表达式无效")) {
    if (/unclosed group|unopened group/.test(message)) return "正则表达式的圆括号没有配对。";
    if (/unclosed character class/.test(message)) return "正则表达式缺少右方括号 ]。";
    return "正则表达式无效，请检查括号、转义符和重复次数。";
  }
  if (message.startsWith("未知单位")) return "大小单位请使用 KB、MB、GB 或 TB。";
  if (message.startsWith("请输入文件大小")) return "请输入文件大小，例如 size:>10mb。";
  return "未能完成搜索，请检查搜索条件后重试。";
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
      if (drives.length && innerHeight < 610) folded.add("types");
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
      error = searchError(v.msg);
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
      if (selectionPending && get(selected)) {
        manualSelection = pathOf(get(selected));
        selectionPending = false;
      } else if (manualSelection && selected >= v.start && selected < v.start + v.rows.length) {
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
    state.busy ? (state.cache ? "同步中…" : state.scanned ? "正在索引…" : "首次建库…") :
    readonly ? "离线清单" : "索引就绪";
  progress.title = (state.upgrading ? "正在升级索引" : state.checking ? "正在同步离线变化" :
    state.building ? "正在优化搜索" : readonly ? "离线清单" : "本地索引") +
    " · " + fmt(state.count) + " 项，点击查看详情";
  progress.setAttribute("aria-label", progress.title);
  if (modal.open && $("index-info")) renderIndexInfo();
  $("total").hidden = !count && !!(opening || state.busy || waiting);
}
function empty() {
  if (count) {
    if (!$("empty").hidden) $("empty").hidden = true;
    return;
  }
  $("empty").hidden = false;
  const failedList = readonly && !state.busy && state.issues.length;
  const msg = error
    ? ["检查搜索条件", error]
    : failedList ? ["无法读取清单", "请检查 EFU 文件是否可用，再重新读取。"]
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
  const action = error ? "修改搜索条件" : failedList ? "重新读取清单" : waiting || state.busy && !state.cache ? "" :
    input.value ? "清空搜索" : scope !== "all" || drive ? "查看全部项目" :
    prefs.exclude.suffixes.length ? "调整排除规则" : "";
  $("empty").innerHTML = icon(error || failedList ? "info" : scope === "stars" ? "stars" : "search") +
    `<b>${msg[0]}</b><span>${esc(msg[1])}</span>` +
    (action ? `<button>${action}</button>` : "");
}
$("empty").onclick = (e) => {
  if (!e.target.closest("button")) return;
  if (error) focus();
  else if (readonly && state.issues.length) rebuild();
  else if (input.value) clear();
  else if (scope !== "all" || drive) go("all");
  else exclusions();
};
// Keep the visible rows and their icon nodes alive between searches.
// Measure the viewport on resize, not after every DOM write.
let viewportHeight = 0, viewportWidth = 0, scrollOffset = 0, showingTiles = false;
const rows = [], iconTemplates = new Map();
// Keep the suffix readable without measuring the row or adding HTML while typing.
function extension(name, kind) {
  const dot = name.lastIndexOf(".");
  return kind !== "folder" && dot > 0 && dot < name.length - 1 ? name.slice(dot) : "";
}
function makeRow() {
  const el = document.createElement("div");
  el.setAttribute("role", "option");
  const star = '<i class="markStar" hidden>' + icon("stars") + "</i>";
  const text = (cell) => cell.appendChild(document.createTextNode(""));
  if (showingTiles) {
    el.innerHTML = '<span class="label"></span>' + star;
    return { el, file: el, label: text(el.firstChild), star: el.lastChild };
  }
  el.innerHTML = '<span class="filename"><span class="label"><span></span><span></span></span>' +
    star + '</span><span></span><span></span><span class="num"></span>';
  const [file, path, modified, size] = el.children;
  const [stem, suffix] = file.firstChild.children;
  return { el, file, label: text(stem), suffix: text(suffix), star: file.lastChild,
    path: text(path), modified: text(modified), size: text(size) };
}
function updateRow(slot, i, r, top) {
  const row = rows[slot] ??= makeRow();
  const el = row.el;
  const cls = (showingTiles ? "tile" : "row cols") + (i === selected ? " selected" : "");
  if (el.className !== cls) {
    el.className = cls;
    el.setAttribute("aria-selected", String(i === selected));
  }
  if (row.index !== i) {
    el.dataset.i = i;
    el.id = "result-" + i;
    row.index = i;
  }
  if (showingTiles && (row.cols !== cols || row.col !== i % cols)) {
    row.cols = cols;
    row.col = i % cols;
    el.style.width = 100 / cols + "%";
    el.style.left = (row.col * 100) / cols + "%";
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
      // All non-folder icons use the same paper shape. Reuse it when a
      // search changes the type at this position instead of cloning a tree.
      if (row.svg && key !== "folder" && row.key !== "folder") {
        row.svg.setAttribute("class", "fileicon f-" + key);
        row.svg.lastElementChild.setAttribute("d", marks[key] || "");
      } else {
        let template = iconTemplates.get(key);
        if (!template) {
          const holder = document.createElement("template");
          holder.innerHTML = fileIcon(r);
          template = holder.content.firstElementChild;
          iconTemplates.set(key, template);
        }
        const svg = template.cloneNode(true);
        if (row.svg) row.svg.replaceWith(svg);
        else row.file.prepend(svg);
        row.svg = svg;
      }
      row.key = key;
    }
    const prev = row.value;
    if (prev?.[0] !== name || prev?.[1] !== path) el.title = path + name;
    if (showingTiles) {
      if (prev?.[0] !== name) row.label.data = name;
    } else {
      if (prev?.[0] !== name || prev?.[2] !== kind) {
        const ext = extension(name, kind);
        row.label.data = ext ? name.slice(0, -ext.length) : name;
        if (row.suffix.data !== ext) row.suffix.data = ext;
      }
      if (prev?.[1] !== path) row.path.data = briefPath(path);
      if (prev?.[4] !== time) row.modified.data = date(time);
      if (prev?.[2] !== kind || prev?.[3] !== size)
        row.size.data = kind === "folder" ? "—" : bytes(size);
    }
    row.value = r;
  }
  if (el.parentNode !== space) space.append(el);
}
function paint() {
  if (!viewportHeight) viewportHeight = scrollBox.clientHeight;
  if (prefs.grid && !viewportWidth) viewportWidth = space.clientWidth;
  cols = prefs.grid ? Math.max(1, Math.floor(viewportWidth / 116)) : 1;
  step = prefs.grid ? 120 : 36;
  const height = Math.ceil(count / cols) * step;
  const viewport = Math.max(0, viewportHeight - 10);
  scale = Math.max(1, (height - viewport) / (15000000 - viewport));
  space.style.height = Math.min(15000000, height) + "px";
  const position = Math.min(scrollOffset, Math.max(0, Math.min(height, 15000000) - viewport));
  // Cover the partially visible last row. At rest on the first page there
  // are no preceding rows to prefetch. Keep a small buffer during scrolling.
  const offset = position * scale;
  const start = Math.max(0, Math.floor(offset / step) - 2) * cols;
  const below = position ? 2 : 0;
  const end = Math.min(count, (Math.ceil((offset + viewportHeight) / step) + below) * cols);
  if (prefs.grid !== showingTiles) {
    space.replaceChildren();
    rows.length = 0;
    showingTiles = prefs.grid;
  }
  let used = 0;
  for (let i = start; i < end; i++) {
    const r = get(i);
    if (!r) {
      request(i);
      continue;
    }
    const top = Math.floor(i / cols) * step - Math.round(position * (scale - 1));
    updateRow(used++, i, r, top);
  }
  while (space.childElementCount > used) space.lastElementChild.remove();
  const total = fmt(count) + " 个项目";
  if ($("total").textContent !== total) $("total").textContent = total;
  const hideTotal = !count && !!(state.restoring || state.busy || waiting);
  if ($("total").hidden !== hideTotal) $("total").hidden = hideTotal;
  empty();
  updateSelection();
}
let inspected, inspectedStar;
function updateSelection() {
  const r = get(selected);
  const active = $("result-" + selected);
  if (active) {
    if (scrollBox.getAttribute("aria-activedescendant") !== active.id)
      scrollBox.setAttribute("aria-activedescendant", active.id);
  } else scrollBox.removeAttribute("aria-activedescendant");
  // The status bar is quiet until the user picks a file.
  const crumb = $("crumb");
  if (crumb.title !== manualSelection || (!r && crumb.title)) {
    crumb.textContent = r && manualSelection ? briefPath(r[1]) + r[0] : "";
    crumb.title = r ? manualSelection : "";
  }
  const panel = $("inspector");
  if (!prefs.detail || !r) {
    if (inspected) panel.replaceChildren();
    inspected = undefined;
    return;
  }
  const starred = isStar(r);
  if (inspected === r && inspectedStar === starred) return;
  inspected = r;
  inspectedStar = starred;
  const starLabel = starred ? "移出收藏" : "加入收藏";
  const ext = extension(r[0], r[2]);
  const info = [ext ? ext.slice(1).toUpperCase() : labels[r[2]], r[2] === "folder" ? "" : bytes(r[3])].filter(Boolean).join(" · ");
  panel.innerHTML = `
    <div class="fileActions">
      <button data-act="properties" title="完整信息" aria-label="完整信息">${icon("info")}</button>
      <button data-act="star" title="${starLabel} (Ctrl+D)" aria-label="${starLabel}" aria-pressed="${starred}">${icon("stars")}</button>
      <button data-act="info" title="关闭详情" aria-label="关闭详情">${icon("close")}</button>
    </div>
    <div class="fileIntro">${fileIcon(r)}
      <div><b title="${esc(r[0])}">${esc(r[0])}</b><small>${esc(info)}</small></div>
    </div>
    <dl>
      <dt>修改日期</dt><dd>${date(r[4])}</dd>
      <dt>所在位置</dt><dd title="${esc(r[1])}">${esc(r[1])}</dd>
    </dl>
    <div class="actions">${readonly ? "" :
      '<button class="primary" data-act="open">打开</button><button class="flat" data-act="reveal">定位</button>'}
      <button class="flat" data-act="copy" title="复制完整路径" aria-label="复制完整路径">${icon("copy")}${readonly ? "复制路径" : ""}</button>
    </div>`;
  panel.scrollTop = 0;
}
let raf;
scrollBox.onscroll = () => {
  scrollOffset = scrollBox.scrollTop;
  cancelAnimationFrame(raf);
  raf = requestAnimationFrame(paint);
  closeMenu();
};
function revealSelection() {
  const top = Math.floor(selected / cols) * step;
  const offset = scrollBox.scrollTop * scale;
  const available = Math.max(0, viewportHeight - 10);
  if (top < offset) scrollBox.scrollTop = Math.floor(top / scale);
  else if (top + step > offset + available)
    scrollBox.scrollTop = Math.ceil((top + Math.min(0, step - available)) / scale);
}
function resizeResults() {
  // Preserve the visible item, not its old pixel offset. A view change can
  // alter all three of the column count, row height and scroll scale.
  const topIndex = Math.floor(scrollOffset * scale / step) * cols;
  const cursor = Math.floor(selected / cols) * step - scrollOffset * scale;
  const visible = selected >= 0 && cursor + step > 0 && cursor < viewportHeight - 5;
  const oldCols = cols, oldStep = step;
  viewportHeight = scrollBox.clientHeight;
  viewportWidth = space.clientWidth;
  scrollOffset = scrollBox.scrollTop;
  paint();
  if (!count || waiting) return;
  if (visible) revealSelection();
  else if (oldCols !== cols || oldStep !== step)
    scrollBox.scrollTop = Math.floor(Math.floor(topIndex / cols) * step / scale);
  if (scrollBox.scrollTop !== scrollOffset) {
    scrollOffset = scrollBox.scrollTop;
    paint();
  }
}
new ResizeObserver(resizeResults).observe(scrollBox);
function select(n, jump = true) {
  if (!count || waiting) return;
  selected = Math.max(0, Math.min(n, count - 1));
  if (jump) revealSelection();
  const previous = space.querySelector(".selected"), next = $("result-" + selected);
  previous?.classList.remove("selected");
  previous?.setAttribute("aria-selected", "false");
  next?.classList.add("selected");
  next?.setAttribute("aria-selected", "true");
  request(selected);
  selectionPending = !get(selected);
  manualSelection = selectionPending ? "" : pathOf(get(selected));
  updateSelection();
}
function view(grid) {
  prefs.grid = grid;
  header();
  resizeResults();
  save();
}
function inspect() {
  prefs.detail = !prefs.detail;
  header();
  resizeResults();
  save();
}
$("list").onclick = () => view(false);
$("grid").onclick = () => view(true);
$("detail").onclick = inspect;

function act(verb) {
  closeMenu();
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
    const previous = document.activeElement;
    const box = document.createElement("textarea");
    box.value = verb === "copy" ? path : r[0];
    box.style.cssText = "position:fixed;left:-9999px";
    document.body.append(box);
    box.select();
    let ok = document.execCommand("copy");
    box.remove();
    previous?.focus({ preventScroll: true });
    toast(ok ? "已复制到剪贴板" : "复制失败");
  }
  if (verb === "reveal" || verb === "open") send(verb, { id, row: selected, path });
}
space.onmousedown = (e) => {
  let el = e.target.closest("[data-i]");
  if (el) {
    scrollBox.focus({ preventScroll: true });
    select(+el.dataset.i, e.button === 0);
  }
};
space.ondblclick = (e) => {
  if (e.target.closest("[data-i]")) act("open");
};
$("inspector").onclick = (e) => {
  const key = e.target.closest("button")?.dataset.act;
  if (key === "properties" && inspected) {
    const r = inspected;
    dialog("项目信息", `<dl class="properties">
      <dt>名称</dt><dd>${esc(r[0])}</dd>
      <dt>大小</dt><dd>${r[2] === "folder" ? "—" : bytes(r[3])}</dd>
      <dt>修改日期</dt><dd>${date(r[4])}</dd>
      <dt>所在位置</dt><dd>${esc(r[1])}</dd></dl>`);
  } else if (key === "info") {
    inspect();
    scrollBox.focus({ preventScroll: true });
  } else if (key) act(key);
};
let menuOwner;
function closeMenu(restore = false) {
  if (pop.hidden) return;
  pop.hidden = true;
  menuOwner?.setAttribute("aria-expanded", "false");
  if (restore) menuOwner?.focus({ preventScroll: true });
  menuOwner = undefined;
}
function menu(x, y, html, cb, owner) {
  if (owner && owner === menuOwner && !pop.hidden) return closeMenu(true);
  closeMenu();
  hideSnap();
  menuOwner = owner;
  owner?.setAttribute("aria-expanded", "true");
  pop.innerHTML = html;
  pop.hidden = false;
  pop.scrollTop = 0;
  const anchor = owner?.getBoundingClientRect();
  const left = anchor ? anchor.right - pop.offsetWidth : x;
  const top = anchor ? anchor.bottom + 6 : y;
  pop.style.left = Math.max(6, Math.min(left, innerWidth - pop.offsetWidth - 8)) + "px";
  pop.style.top = Math.max(6, Math.min(top, innerHeight - pop.offsetHeight - 8)) + "px";
  pop.onclick = (e) => {
    const key = e.target.closest("button")?.dataset.key;
    if (!key) return;
    closeMenu(true);
    cb(key);
  };
}
function menuKey(e) {
  if (pop.hidden) return false;
  const items = [...pop.querySelectorAll("button:enabled")];
  const i = items.indexOf(document.activeElement);
  switch (e.key) {
    case "ArrowDown": items[(i + 1) % items.length]?.focus(); break;
    case "ArrowUp": items[(i <= 0 ? items.length : i) - 1]?.focus(); break;
    case "Home": items[0]?.focus(); break;
    case "End": items.at(-1)?.focus(); break;
    case "Escape": closeMenu(true); break;
    case "Tab": closeMenu(true); return false;
    case "Enter": case " ":
      if (i >= 0) items[i].click();
      else closeMenu(true);
      break;
    default: return false;
  }
  e.preventDefault();
  return true;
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
    (readonly ? "" : item("open", "open", "打开", "Enter") +
      item("reveal", "folder", "在资源管理器中显示", "Ctrl ↵") + "<hr>") +
      item("copy", "copy", "复制完整路径", "Ctrl ⇧ C") +
      item("name", "doc", "复制名称") +
      "<hr>" +
      item("star", "stars", isStar(get(selected)) ? "移出收藏" : "加入收藏", "Ctrl D") +
      item("info", "info", prefs.detail ? "隐藏信息" : "显示信息", "空格"),
    act,
  );
};
$("filters").onclick = () => {
  menu(
    0, 0,
    Object.entries({path: "folder", case: "matchCase", regex: "regex"})
      .map(([k, symbol]) =>
        `<button data-key="${k}" aria-pressed="${opts[k]}">${icon(symbol)}${filterLabels[k]}${opts[k] ? icon("check") : ""}</button>`)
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
    $("filters"),
  );
};
document.addEventListener(
  "mousedown",
  (e) => {
    if (!pop.contains(e.target) && !menuOwner?.contains(e.target)) closeMenu();
  },
  true,
);
function dialog(title, body) {
  dismissDrawer();
  closeMenu();
  hideSnap();
  modal.innerHTML = `<div class="modalHead"><h2 id="modal-title">${title}</h2>
    <button aria-label="关闭" id="dismiss">${icon("close")}</button></div>
    <div id="dialog-notice" role="status" hidden></div><div class="modalBody">${body}</div>`;
  $("dismiss").onclick = () => modal.close();
  if (!modal.open) modal.showModal();
  $("dismiss").focus({ preventScroll: true });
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
          aria-label="要排除的文件后缀" aria-describedby="suffix-tip suffix-error" autocomplete="off" maxlength="4096">
        <button id="suffix-add" class="flat" type="submit">添加</button>
      </div>
      <p id="suffix-tip">用空格或逗号分隔，不区分大小写。</p>
      <div id="suffix-error" role="alert" hidden></div>
      <div id="suffix-list" aria-label="已选后缀" aria-live="polite"></div>
      <label class="pair" id="suffix-folders-label">同时隐藏匹配的文件夹及其内容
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
      ? "例如，隐藏 .git 目录，保留 .gitignore 文件。"
      : "仅隐藏匹配的文件。文件夹和其中的其他文件仍会显示。";
  }
  function validate() {
    const bad = suffixTokens(field.value).includes(null);
    errorBox.hidden = !bad;
    errorBox.textContent = bad ? "请填写后缀，如 .git 或 .tar.gz，不能包含路径。" : "";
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
     <label class="pair"><span>拼音搜索<small>输入 baogao 或 bg 找到“报告”</small></span><input id="py" type="checkbox" role="switch"></label>
     <button id="edit-exclusions">排除文件后缀<span>${esc(suffixSummary()) || "未设置"}</span>${icon("next")}</button>
     <div class="pair">全局唤起<kbd>${hotkey ? "Ctrl + Alt + Space" : "快捷键不可用"}</kbd></div>
     <div class="about"><span class="identity"><i aria-hidden="true">${$("brand").innerHTML.replace(/(id="|url\(#)/g, "$1about-")}</i>Focus ${esc(version)}</span>
     <p>索引、设置和收藏仅保存在本机。</p></div>`,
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
  const keys = [
    ["聚焦搜索框", "Ctrl + F"], ["选择结果", "↑  ↓"], ["打开", "Enter"], ["在资源管理器中定位", "Ctrl + Enter"],
    ["显示或隐藏详情", "列表中按空格"], ["加入或移出收藏", "Ctrl + D"], ["复制完整路径", "Ctrl + Shift + C"],
    ["列表或图标视图", "Ctrl + 1 / 2"], ["后退或前进", "Alt + ← / →"], ["清空搜索", "Esc"],
    ["刷新列表", "Ctrl + R"], ["偏好设置", "Ctrl + ,"],
  ];
  keys.push([readonly ? "重新读取清单" : "重建索引", "F5"]);
  dialog(
    "搜索帮助",
    `<div class="tabs" role="group" aria-label="帮助内容">
      <button aria-controls="examples" aria-pressed="true">搜索语法</button>
      <button aria-controls="shortcuts" aria-pressed="false">快捷键</button>
    </div>
    <div id="examples"><p>点击示例，在全部项目中搜索。</p>` +
      samples.map(([s, d], i) =>
        `<button class="sample" data-example="${i}"><code>${esc(s)}</code><span>${d}</span></button>`).join("") +
    '</div><div id="shortcuts" hidden>' +
      keys.map(([label, key]) => `<div class="keyRow">${label}<kbd>${key}</kbd></div>`).join("") +
    "</div>",
  );
  modal.querySelector(".tabs").onclick = (e) => {
    const tab = e.target.closest("button");
    if (!tab) return;
    for (const b of modal.querySelectorAll(".tabs button")) {
      b.setAttribute("aria-pressed", String(b === tab));
      $(b.getAttribute("aria-controls")).hidden = b !== tab;
    }
  };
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
    toast(readonly ? "正在重新读取清单" : "正在重新扫描，原有结果仍可搜索");
  }
}
function renderIndexInfo() {
  $("indexed").textContent = fmt(state.count);
  $("index-state").textContent = state.restoring ? "正在读取本地索引" : state.upgrading ? "正在升级索引，请保持应用运行" :
    state.busy ? (readonly ? "正在打开清单" : "正在扫描") : state.checking ? "正在同步离线变化" :
    readonly ? "只读 EFU 清单" : state.cache ? "已载入本地索引" : "扫描完成";
  $("index-speed").textContent = state.accelerated ? "已启用" : state.building ? "创建中" : "准备中";
  if (!readonly) $("index-skipped").textContent = fmt(state.skipped);
  $("index-warnings").textContent = state.issues.length ?
    (readonly ? "无法读取清单，请检查文件和读取权限。" : "无法保存本地索引，请检查可用空间与目录权限。") : "";
  $("rebuild").disabled = !!(state.busy || state.restoring);
}
function indexInfo() {
  dialog(
    "索引状态",
    `<div id="index-info"><div class="indexCount"><b id="indexed"></b> 个项目</div>
      <p id="index-state"></p>
      <dl>
        <dt>搜索范围</dt><dd>${readonly ? "离线清单" : drives.map(esc).join("、")}</dd>
        <dt>文件名快速索引</dt><dd id="index-speed"></dd>
        ${readonly ? "" : '<dt>无法读取的目录</dt><dd id="index-skipped"></dd>'}
      </dl>
      <p id="index-warnings"></p>
      ${readonly ? "<p>可搜索文件或复制路径。</p>" :
        "<p>仅索引名称、路径、大小和修改时间。跳过无权限的目录、回收站和目录链接内的内容。</p>"}
      <button class="flat" id="rebuild">${icon("refresh")}${readonly ? "重新读取清单" : "重建索引"}<kbd>F5</kbd></button>
    </div>`,
  );
  renderIndexInfo();
  $("rebuild").onclick = () => {
    modal.close();
    rebuild();
  };
}
$("options").onclick = settings;
$("help").onclick = help;
$("progress").onclick = indexInfo;
document.addEventListener("keydown", (e) => {
  if (composing || e.isComposing || modal.open) return;
  if (e.ctrlKey || e.altKey || e.key === "F1") closeMenu();
  if (menuKey(e)) return;
  let k = e.key.toLowerCase(),
    c = e.ctrlKey;
  if (e.altKey && e.code === "Space") systemMenu(10, 43);
  else if (e.target.closest("button") && (k === "enter" || k === " ")) return;
  else if (k === "escape") {
    if (!fly.hidden) {
      hideSnap();
      $("max").focus();
    } else if (document.body.classList.contains("drawer")) dismissDrawer();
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
  closeMenu();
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
  closeMenu();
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
window.addEventListener("blur", () => {
  hideSnap();
  closeMenu();
});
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
  menu(0, 0,
    item("prev", "back", "后退", "Alt + ←") + item("next", "next", "前进", "Alt + →") + "<hr>" +
    item("list", "list", "列表视图", "Ctrl + 1") + item("grid", "grid", "图标视图", "Ctrl + 2") +
    item("detail", "pane", prefs.detail ? "隐藏详情" : "显示详情", "空格") +
    item("help", "help", "搜索帮助", "F1"), (key) => $(key).click(), $("more"));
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
    if (!e.target.closest("button, #tools")) systemMenu(e.clientX, e.clientY);
  };
  area.ondblclick = (e) => {
    if (!e.target.closest("button, #tools")) send("max");
  };
  // Wait for a real drag so a double-click isn't consumed by the native move loop.
  area.onpointerdown = (e) => {
    if (e.button !== 0 || e.target.closest("button, #tools")) return;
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
