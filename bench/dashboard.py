"""Combine two measured reports into one portable, offline HTML file."""
import argparse
import json
from pathlib import Path
from report import render, JS


def panel(folder):
    data = json.loads((folder / 'summary.json').read_text('utf8'))
    report = render(data)
    content = report.split('<main class="wrap">',1)[1].split('</main>',1)[0]
    desktop = folder / 'desktop.json'
    if desktop.exists():
        desktop_rows = ""
        for key, title in [('desktop.json', '收到结果后立即查询'), ('desktop-paced.json','收到结果后等待 60 ms')]:
            source = folder / key
            if not source.exists():
                continue
            r = json.loads(source.read_text('utf8'))
            if r['sha256'] != data['sha256'] or r['version'] != data['focus']:
                raise ValueError('Mismatched desktop data')
            desktop_rows += f"""<tr><th scope="row">{title}</th>
              <td>{r['attempts']}</td><td>{r['p50']:.2f} ms</td><td>{r['p95']:.2f} ms</td></tr>"""
        ui = f"""<section class="desktop"><div>
        <h3>Focus 窗口中的首屏更新</h3>
        <p>相同清单和查询项，单独启动 WebView2 窗口。每组预热 1 轮，测量 3 轮，逐次核对命中总数。从提交查询计时到首屏 DOM 更新，含界面通信，排除两次输入的间隔、物理按键、输入法与显示器刷新。此项仅测 Focus，未纳入上方的两端比值。</p></div>
        <div class="scroll"><table><thead><tr><th>提交节奏</th><th>样本</th><th>P50</th><th>P95</th></tr></thead><tbody>{desktop_rows}</tbody></table></div>
        </section>"""
        content = content.replace('<section id="method">',ui+'<section id="method">')
    before, rest = report.split('<main class="wrap">', 1)
    footer = rest.split('</main>', 1)[1]
    return content, before + '<main class="wrap">' + content + '</main>' + footer


STYLE = """
.dataTabs{display:flex;gap:3px;padding:3px;background:#eef1f6;border-radius:10px;align-items:center}
.dataTabs button{font:inherit;font-weight:550;cursor:pointer;color:#435371;border-radius:7px;padding:6px 15px;white-space:nowrap;border:none;background:none}
.dataTabs button[aria-pressed=true]{background:white;box-shadow:0 1px 4px #20345325;color:#0758c3}
.dataTabs button:hover{color:#0758c3}
.desktop{display:grid;grid-template-columns:1fr 1.1fr;align-items:center;background:#e9f2ff;border:1px solid #dbe5f7;border-radius:16px;padding:24px 27px;gap:32px}
.desktop h3{margin:0 0 5px;font-size:17px}
.desktop p{font-size:13px;margin:0;line-height:1.7;max-width:68ch}
.desktop table{min-width:380px;width:100%;font-size:13px}.desktop td,.desktop th{padding:12px 10px}
@media(max-width:980px){.desktop{grid-template-columns:1fr;gap:12px;padding:18px}.desktop p{max-width:initial}}
@media(max-width:900px){header time{display:none}.top{gap:12px;flex-wrap:wrap;padding:12px 0}.top nav{gap:12px}.dataTabs{margin-left:auto}}
@media(max-width:700px){.top nav{display:none}.dataTabs button{padding:5px 9px}.brand span{display:none}.desktop table{min-width:345px}}
"""


def main(synthetic, software, output):
    _, page = panel(synthetic)
    b, _ = panel(software)
    tabs = """<div class="dataTabs" role="group" aria-label="选择测试数据">
    <button aria-pressed="true">百万合成文件</button><button aria-pressed="false">Windows 组件</button>
    </div>"""
    page = page.replace('<nav>', tabs + '<nav>').replace('</style>',STYLE+'</style>')
    page = page.replace('<a href="#method">', '<a href="#cost">资源</a><a href="#method">')
    script = """
    function bindTable() {""" + JS + """
    }
    const main = document.querySelector("main");
    const slides = [main.innerHTML, document.getElementById("software").innerHTML];
    const tabs = Array.from(document.querySelectorAll(".dataTabs button"));
    tabs.forEach((btn,i) => btn.addEventListener("click", () => {
      if (btn.getAttribute("aria-pressed") === "true") return;
      tabs.forEach((t,k) => t.setAttribute("aria-pressed",String(i===k)));
      main.innerHTML = slides[i];
      bindTable();
      window.scrollTo(0,0);
    }));
    bindTable();
    """
    page = page.replace('<script>'+JS+'</script>',
        '<template id="software">'+b+'</template><script>'+script+'</script>')
    output.parent.mkdir(parents=True,exist_ok=True)
    output.write_text(page, encoding='utf8')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ('synthetic', 'software', 'output'):
        p.add_argument(arg, type=Path)
    opts = p.parse_args()
    main(opts.synthetic, opts.software, opts.output)

