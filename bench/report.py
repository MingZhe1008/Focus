"""Produce a standalone, offline report from a measured Focus / Everything run."""
import argparse
import html
import json
import math
from pathlib import Path

GROUPS = {
    "filters": "通配符及组合筛选",
    "short": "短字符",
    "type": "扩展名片段",
    "word": "英文关键词",
    "zh": "中文关键词",
    "rare": "低频与零命中",
    "typing": "逐字输入前缀",
    "all": "全部查询",
}
METRICS = ("focus_p50", "everything_p50", "focus_p95", "everything_p95")


def esc(text):
    return html.escape(str(text), quote=True)


def label(group):
    return esc(GROUPS.get(group, group))


def number(value, decimals=3):
    """Keep enough precision to render short native timings."""
    if value is None or not math.isfinite(float(value)):
        return "—"
    value = float(value)
    if value == 0:
        return "0"
    digits = max(decimals, 2 - math.floor(math.log10(abs(value))))
    return f"{value:,.{min(digits, 9)}f}"


def ratio(row, pct="p50"):
    focus = row["focus_" + pct]
    other = row["everything_" + pct]
    return other / focus if focus and focus > 0 and other is not None else None


def factor(row, pct="p50", colored=True):
    value = ratio(row, pct)
    if value is None:
        return "—"
    cls = ("blue" if value > 1 else "amber" if value < 1 else "") if colored else ""
    return f'<strong class="{cls}">{number(value, 2)}×</strong>'


def calc_sentence(row, pct):
    a, b = row["focus_" + pct], row["everything_" + pct]
    if min(a, b) <= 0:
        return "有耗时低于计时精度，暂不计算相对差异。"
    if a == b:
        return f"两者的 {pct.upper()} 相同。"
    winner = "Focus" if a < b else "Everything"
    drop = 100 * (1 - min(a, b) / max(a, b))
    return f"{winner} 的 {pct.upper()} 延迟较低，少用 {drop:.2f}% 的时间。"


def version(name, value):
    value = str(value)
    return esc(value if value.lower().startswith(name.lower()) else f"{name} {value}")


def chart(row, pct):
    result = []
    max_ms = max(row[key] for key in METRICS) or 1
    for key, title, style in (("focus", "Focus", "blue"), ("everything", "Everything", "amber")):
        value = row[f"{key}_{pct}"]
        result.append(
            f'<div class="lane {style}"><b>{title}</b>'
            f'<div class="track"><i style="width:{100 * value / max_ms:.7f}%"></i></div>'
            f'<span>{number(value)} <small>ms</small></span></div>'
        )
    return "".join(result)


def cells(item, checked):
    output = []
    for key in METRICS:
        cls = "focus" if key.startswith("focus") else "everything"
        output.append(f'<td class="{cls}" data-num="{item[key]}">{number(item[key])}</td>')
    return "".join(output) + f'<td data-num="{ratio(item) or 0}">{factor(item, colored=checked)}</td>'


def table_head(first, second, sortable=False):
    headers = [first, second, "Focus P50", "Everything P50", "Focus P95", "Everything P95", "P50 比值"]
    items = []
    for n, key in enumerate(headers):
        cls = ' class="focus"' if n in (2, 4) else ' class="everything"' if n in (3, 5) else ""
        if sortable:
            key = f'<button type="button" data-col="{n}">{key}<i aria-hidden="true">↕</i></button>'
        items.append(f'<th scope="col"{cls}>{key}</th>')
    return '<thead><tr>' + "".join(items) + '</tr></thead>'


def cost_row(data, name, key, unit):
    entry = data.get(key) or {}
    focus, other = entry.get("focus"), entry.get("everything")
    if focus is not None and other is not None:
        difference = focus - other
        delta = ("+" if difference > 0 else "") + number(difference, 1)
    else:
        delta = "—"
    return (
        f'<tr><th scope="row">{name} <small>({unit})</small></th>'
        f'<td>{number(focus, 1)}</td><td>{number(other, 1)}</td><td>{delta}</td></tr>'
    )


def render(data):
    groups = data["groups"]
    queries = data["queries"]
    overall = next((g for g in groups if g["group"] == "all"), None)
    if not overall:
        raise ValueError("Expected an all group with percentiles from the full measured sample")
    attempts, passed = int(data["attempts"]), int(data["pass"])
    ok = attempts > 0 and passed == attempts
    sorted_results = data.get("sorted", False)
    scope = "按修改时间降序" if sorted_results else "按各自的返回顺序"
    crosscheck = "总数与首批结果逐次核对" if sorted_results else "按本轮配置核对查询结果"
    integrity = "校验通过" if ok else "校验未全部通过"
    warning = "" if ok else (
        '<div class="warning" role="alert">本轮结果存在不一致或缺少校验。'
        '下方时延仅供排查，不能据此判定谁更快。</div>'
    )
    wins = sum(q["focus_p50"] < q["everything_p50"] for q in queries)
    losses = sum(q["focus_p50"] > q["everything_p50"] for q in queries)
    draws = len(queries) - wins - losses
    counts = f'按查询项的中位数比较，Focus 在 {wins} 项中更快，Everything 在 {losses} 项中更快'
    counts += f'，另有 {draws} 项持平。' if draws else '。'
    words = calc_sentence(overall, "p50") + counts if ok else "请先排查结果差异，再比较性能。"
    chip_class = "ok" if ok else "bad"
    group_rows = []
    for g in sorted(groups, key=lambda r: r["group"] == "all"):
        cls = ' class="sum"' if g["group"] == "all" else ""
        group_rows.append(
            f'<tr{cls}><th scope="row">{label(g["group"])}</th>'
            f'<td>{int(g["n"]):,}</td>{cells(g, ok)}</tr>'
        )
    options = []
    for group in dict.fromkeys(q["group"] for q in queries):
        options.append(f'<option value="{esc(group)}">{label(group)}</option>')
    details = []
    for q in queries:
        n = int(q["hits"])
        details.append(
            f'<tr data-group="{esc(q["group"])}"><th scope="row">'
            f'<code>{esc(q["query"]) or "（空查询）"}</code><small>{label(q["group"])}</small></th>'
            f'<td data-num="{n}">{n:,}</td>{cells(q, ok)}</tr>'
        )
    fv = version("Focus", data["focus"])
    ev = version("Everything", data["everything"])
    notes = "".join(f"<li>{esc(note)}</li>" for note in data.get("notes", []))
    intro_ratio = factor(overall, "p50", colored=False) if ok else "待核对"
    p95_ratio = factor(overall, "p95", colored=False) if ok else "待核对"
    return f"""<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<title>Focus 与 Everything 文件搜索基准</title>
<style>{CSS}</style></head><body>
<header><div class="wrap top"><div class="brand">
<svg width="25" height="25" viewBox="0 0 32 32" aria-hidden="true"><rect width="32" height="32" rx="8" fill="#125ce5"/><circle cx="14" cy="14" r="7.4" fill="none" stroke="white" stroke-width="2.5"/><path d="m20 20 5 5" stroke="white" stroke-width="3" stroke-linecap="round"/><path d="M14 9.5 15 13 18.5 14 15 15 14 18.5 13 15 9.5 14 13 13Z" fill="white"/></svg>
Focus <span>性能实测</span></div>
<nav><a href="#groups">分组</a><a href="#queries">明细</a><a href="#method">方法</a></nav><time>{esc(data["date"])}</time>
</div></header>
<main class="wrap">
<div class="intro">
<div class="eyebrow">WINDOWS &nbsp; / &nbsp; FILE SEARCH</div>
<h1>Focus 与 Everything <span>搜索延迟对比</span></h1>
<p>{int(data["records"]):,} {esc(data["corpus_label"])}，{len(queries)} 个查询项。测量预热后从发出请求到收到总数和最多前 {int(data["limit"])} 条结果的耗时。</p>
</div>
{warning}
<section class="hero">
<div class="heroText">
<div class="metric">中位延迟比 <span>Everything ÷ Focus</span></div>
<div class="huge">{intro_ratio}</div>
<p>{words}</p>
<div class="check {chip_class}">{integrity} &nbsp; {passed:,} / {attempts:,}</div>
</div>
<div class="barplot" aria-label="两项指标共用线性时间刻度，越短越好">
<div class="legend">常驻进程响应时间 <span>越短越好</span></div>
<div class="plotLabel">P50 <span>中位数</span><em>{intro_ratio}</em></div>
{chart(overall,"p50")}
<div class="plotLabel">P95 <span>第 95 百分位</span><em>{p95_ratio}</em></div>
{chart(overall,"p95")}
</div></section>
<p class="caption">比值大于 1 表示 Focus 耗时更短。P95 表示约 95% 的查询在该时长内完成。两组条形图使用相同的线性刻度。</p>
<section id="groups"><h2><span>01</span>哪些查询更快</h2>
<p>耗时单位为毫秒。逐字输入组逐条测量前缀查询，不含打字间隔或界面绘制。</p>
<div class="scroll"><table>
{table_head("查询组","样本数")}
<tbody>{''.join(group_rows)}</tbody>
</table></div></section>
<section id="queries">
<h2><span>02</span>逐项核对</h2>
<p>每行是一项查询在多轮测量中的结果。点击列名可排序，切换筛选仅影响此表。</p>
<div class="controls">
<input type="search" id="needle" placeholder="搜索查询词" aria-label="搜索查询词">
<select id="group" aria-label="选择查询组"><option value="">全部查询组</option>{''.join(options)}</select>
<label><input id="losses" type="checkbox"> 仅显示 Focus 较慢的项</label>
<output id="count" aria-live="polite">{len(queries)} 项</output>
</div>
<div class="scroll large"><table id="items">
{table_head("查询词","命中数",True)}
<tbody>{''.join(details)}</tbody>
</table><div id="empty" hidden>没有符合当前筛选条件的查询</div></div>
</section>
<section id="cost"><h2><span>03</span>建索引和内存开销</h2>
<p>索引时间来自单次 EFU 文件清单导入，无法代表真实磁盘首扫。进程工作集包含驻留在内存中的页面，运行期间可能变化。</p>
<div class="scroll"><table class="cost">
<thead><tr><th scope="col">指标</th><th scope="col">Focus</th><th scope="col">Everything</th><th scope="col">Focus 减 Everything</th></tr></thead>
<tbody>{cost_row(data,"单次导入","index_ms","ms")}{cost_row(data,"进程工作集","rss_mb","MB")}</tbody>
</table></div></section>
<section id="method">
<h2><span>04</span>测量条件与适用范围</h2>
<div class="methodGrid">
<dl>
<dt>版本</dt><dd>{fv}<br>{ev}</dd>
<dt>处理器</dt><dd>{esc(data["cpu"])}</dd>
<dt>系统</dt><dd>{esc(data["os"])}</dd>
<dt>轮次</dt><dd>预热 {int(data["warmup"])} 轮，正式 {int(data["rounds"])} 轮</dd>
<dt>语料校验</dt><dd><small>SHA-256</small><code>{esc(data["sha256"])}</code></dd>
</dl>
<ul>
<li>Focus 为独立实现的 Windows 文件搜索工具。两端使用同一份文件名清单，按文件名或组合条件搜索，忽略大小写，关闭拼音和整条正则匹配。</li>
<li>每次返回命中总数和最多 {int(data["limit"])} 条结果，{scope}。{crosscheck}。Focus 未启用查询结果缓存。</li>
<li>计时包括进程间通信、查询处理、组包和传输。不含 Python 对每条结果的解码、输入防抖和用户界面的绘制。</li>
<li>结论只适用于本机、本次语料和指定查询。不能直接推断全文检索、整盘建库、连续文件变化或其他版本的速度。</li>
{notes}
</ul></div></section>
</main><footer class="wrap">Focus &nbsp; / &nbsp; Windows 文件搜索基准 <a href="#">返回顶部 ↑</a></footer>
<script>{JS}</script></body></html>"""

CSS = r"""
:root{
 --ink:#101d35;--mute:#52637a;--line:#dce2ec;--blue:#0758c3;--amber:#984408;
 --mono:"Cascadia Mono","Consolas","Noto Sans SC",monospace;
 font:15px/1.62 "Segoe UI Variable Text","Noto Sans SC","Microsoft YaHei UI",sans-serif;
 font-variant-numeric:tabular-nums;color:var(--ink);background:#f7f9fd;
}
*{box-sizing:border-box}
body{margin:0}
.wrap{width:min(1120px,92%);margin:auto}
a{color:inherit;text-decoration:none}
a:hover{color:var(--blue)}
header{background:white;border-bottom:1px solid var(--line)}
.top,.brand,nav,.controls,footer,.legend,.metric,.plotLabel{display:flex;align-items:center}
.top{min-height:64px;gap:32px;font-size:13px}
.brand{font-size:21px;font-weight:740;letter-spacing:-.4px;gap:9px}
.brand span{color:var(--mute);margin-left:8px;font-size:14px;font-weight:500}
nav{margin-left:auto;gap:24px}
time{font-family:var(--mono);color:var(--mute)}
.intro{padding:38px 0 23px}
.eyebrow{font:600 12px var(--mono);color:var(--blue);letter-spacing:.11em}
h1,h2,p,dl,ul{margin:0}h1 span{white-space:nowrap}
h1{font-size:clamp(25px,3vw,40px);letter-spacing:-.04em;line-height:1.25;margin:9px 0 12px}
p{color:var(--mute);text-wrap:pretty}
.warning{padding:12px 18px;color:#8c2a0d;background:#ffeddc;border-left:4px solid #cf460e;margin-bottom:14px}
.hero{display:grid;grid-template-columns:4fr 6fr;background:#112440;color:white;border-radius:18px;overflow:hidden}
.heroText{padding:29px 32px;display:flex;flex-direction:column;align-items:start}
.metric,.legend{font-size:15px;font-weight:620;gap:10px}
.metric span,.legend span{font-size:12px;color:#c2cfe3;font-weight:400}
.huge{font:640 clamp(40px,5vw,72px)/1.12 "Bahnschrift","Noto Sans SC",sans-serif;letter-spacing:-.035em;margin:7px 0 10px;overflow-wrap:anywhere;max-width:100%}
.hero p{color:#e1e8f5;font-size:14px;margin-bottom:18px}
.check{font-size:13px;margin-top:auto}
.check:before{content:"";display:inline-block;width:7px;height:7px;border-radius:50%;margin-right:8px;background:currentColor}
.ok{color:#83e6c2}.bad{color:#ffb89a}
.barplot{padding:29px 32px 28px;background:#172f51}
.legend{justify-content:space-between;margin-bottom:8px}
.plotLabel{font-size:14px;gap:8px;margin:15px 0 4px;font-weight:640}
.plotLabel span{font-weight:400;color:#bccbe1;font-size:12px}
.plotLabel em{margin-left:auto;font-style:normal}
.lane{display:grid;align-items:center;gap:13px;grid-template-columns:82px 1fr 100px;min-height:31px}
.lane b{font-size:13px;font-weight:580}
.lane span{text-align:right;color:#f8fbff;font-weight:540;font-size:15px;white-space:nowrap}
.lane small{color:#bccbe1;font-size:11px}
.blue,.focus{color:var(--blue)}
.amber,.everything{color:var(--amber)}
.lane.blue{color:#89c8ff}.lane.amber{color:#ffbd81}
.track{background:#ffffff17;height:9px}
.track i{height:100%;display:block;background:currentColor}
.caption{margin-top:12px;font-size:13px}
section:not(.hero){margin:32px 0;scroll-margin:16px}
h2{font-size:22px;letter-spacing:-.01em;display:flex;gap:13px;align-items:center}
h2 span{font:600 14px var(--mono);color:var(--blue);border-right:1px solid #b2c4dc;padding-right:12px}
h2 + p{margin:5px 0 14px;font-size:14px}
.scroll{border:1px solid var(--line);border-radius:12px;overflow:auto;background:white}
.large{max-height:510px}
table{border-collapse:separate;border-spacing:0;width:100%;font-size:14px;white-space:nowrap;text-align:right}
th,td{padding:10px 14px;border-top:1px solid #e7ecf3}
th{font-weight:560}
th:first-child{text-align:left}
thead th{font-size:13px;background:#edf1f8;border-top:none;position:sticky;top:0;z-index:1}
tbody tr:hover{background:#f4f8fe}
.sum{background:#eff5ff;font-weight:650}
.sum th{font-weight:700}
tbody code{font:600 14px var(--mono);overflow-wrap:anywhere;white-space:normal}
tbody th small{margin-left:10px;font-size:12px;font-weight:400;color:var(--mute)}
.controls{gap:15px;margin:12px 0;font-size:13px;flex-wrap:wrap}
input[type=search],select{background:white;padding:7px 11px;font:inherit;border:1px solid #c6d1df;border-radius:7px;color:inherit}
label{display:flex;gap:5px;align-items:center;cursor:pointer}
input[type=checkbox]{accent-color:var(--blue)}
output{margin-left:auto;color:var(--mute)}
button{padding:0;border:none;font:inherit;cursor:pointer;color:inherit;background:none}
button i{font-style:normal;color:#68778f;padding-left:4px}
button:hover,button:focus-visible{color:var(--blue);text-decoration:underline}
#empty{padding:35px;text-align:center;color:var(--mute)}
.methodGrid{display:grid;grid-template-columns:2fr 3fr;gap:34px;margin-top:15px;font-size:14px}
dl{display:grid;grid-template-columns:auto 1fr;gap:10px 14px;padding:18px;background:#ecf1f8;border-radius:11px;align-content:start}
dt{color:var(--mute)}
dd{margin:0;word-break:break-word}
dd code{display:block;word-break:break-all;font:12px/1.5 var(--mono)}
ul{padding-left:18px}
li{margin:0 0 10px}
li::marker{color:var(--blue)}
footer.wrap{justify-content:space-between;border-top:1px solid var(--line);padding:19px 0 27px;color:var(--mute);font-size:13px}
@media(max-width:920px){
 .hero{grid-template-columns:1fr}
 .heroText,.barplot{padding:23px}
 .huge{font-size:50px}
 .methodGrid{grid-template-columns:1fr;gap:20px}
}
@media(max-width:600px){
 .wrap{width:93%}.intro{padding-top:24px}
 .brand span,nav{display:none}time{margin-left:auto}
 .top{min-height:52px}
 .heroText,.barplot{padding:18px}
 .lane{grid-template-columns:70px 1fr 82px;gap:9px}
 .lane b{font-size:12px}.lane span{font-size:13px}
 .controls{gap:9px}
 .controls input[type=search]{width:52%;min-width:120px}
 .controls select{width:44%}
 th,td{padding:9px 11px}
 tbody th small{display:block;margin:0}
}
@media print{
 @page{size:A4;margin:14mm}
 :root{background:white;font-size:11pt;print-color-adjust:exact;-webkit-print-color-adjust:exact}
 .wrap{width:100%}nav,.controls,footer a,button i{display:none}
 time{margin-left:auto}
 .intro{padding:14px 0}
 .hero{grid-template-columns:4fr 6fr}
 .heroText,.barplot{padding:15px}
 .lane{grid-template-columns:70px 1fr 90px}
 .huge{font-size:38px}
 table,thead th,tbody code,tbody th small{font-size:8pt}
 th,td{padding:5px}
 .scroll{overflow:visible;max-height:none;border-radius:0}
 #queries{break-before:page}
 tr,#cost,#method,.hero{break-inside:avoid}
 h2,h2 + p{break-after:avoid}
 thead th{position:static}
}
"""

JS = r"""
"use strict";
const $ = id => document.getElementById(id);
const table = $("items"), body = table.tBodies[0], rows = Array.from(body.rows);
const buttons = [...table.querySelectorAll("button")];
let current = -1, direction = 1;
function applyFilters(){
  const q = $("needle").value.toLowerCase().trim(), group = $("group").value;
  let shown = 0;
  for(const row of rows){
    const text = row.querySelector("code").textContent.toLowerCase();
    const slower = +row.cells[2].dataset.num > +row.cells[3].dataset.num;
    row.hidden = (group && group !== row.dataset.group) ||
                 ($("losses").checked && !slower) || !text.includes(q);
    if (!row.hidden) shown++;
  }
  $("empty").hidden = shown !== 0;
  $("count").textContent = shown+" / "+rows.length+" 项";
}
for(const id of ["needle","group","losses"]) $(id).addEventListener("input",applyFilters);
buttons.forEach(btn => btn.addEventListener("click",()=>{
  const col = +btn.dataset.col;
  direction = current === col ? -direction : (col === 0 ? 1 : -1);
  current = col;
  for(const b of buttons){
    b.parentNode.removeAttribute("aria-sort");
    b.querySelector("i").textContent = "↕";
  }
  btn.querySelector("i").textContent = direction === 1 ? "↑" : "↓";
  btn.parentNode.setAttribute("aria-sort", direction === 1 ? "ascending" : "descending");
  const sorted = rows.slice().sort((a,b)=>{
    const left=a.cells[col],right=b.cells[col];
    const cmp = col ? +left.dataset.num - +right.dataset.num :
      left.querySelector("code").textContent.localeCompare(right.querySelector("code").textContent,"zh-CN");
    return cmp * direction;
  });
  body.replaceChildren(...sorted);
}));
applyFilters();
"""


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path)
    parser.add_argument("html", type=Path)
    args = parser.parse_args()
    report = render(json.loads(args.summary.read_text(encoding="utf-8-sig")))
    args.html.write_text(report, encoding="utf-8")

