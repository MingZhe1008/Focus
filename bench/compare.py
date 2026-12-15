"""Compare two independent, persistent Windows processes against an identical EFU."""
import argparse
import contextlib
import csv
import ctypes
import datetime
import hashlib
import json
import math
import os
import platform
import random
import statistics
import subprocess
import sys
import time
import winreg
from pathlib import Path
from corpus import GROUPS, make
from evbench import Everything
from report import render

ROOT = Path(__file__).resolve().parents[1]
clock = time.perf_counter_ns
LIMIT = 160
SEED = 764901


def working_mb(pid):
    k = ctypes.WinDLL("kernel32")
    p = ctypes.WinDLL("psapi")
    k.OpenProcess.restype = ctypes.c_void_p
    handle = ctypes.c_void_p(k.OpenProcess(0x0410, 0, pid))
    try:
        counters = (ctypes.c_size_t * 10)()
        if not handle or not p.GetProcessMemoryInfo(handle, ctypes.byref(counters), ctypes.sizeof(counters)):
            raise OSError("Unable to read process working set")
        # PROCESS_MEMORY_COUNTERS: two DWORDs then peak WS, current WS.
        return counters[2] / 1_000_000
    finally:
        if handle:
            k.CloseHandle(handle)


def cpu():
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
        return winreg.QueryValueEx(key,"ProcessorNameString")[0].strip()


class Focus:
    def __init__(self, path, exe):
        self.path, self.exe = path, exe

    def __enter__(self):
        start = clock()
        self.proc = subprocess.Popen([self.exe, self.path], stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            self.pid = self.proc.pid
            msg = self.proc.stdout.readline()
            self.startup_ns = clock() - start
            self.info = json.loads(msg)
            if self.info["type"] != "ready" or not self.info["accelerated"]:
                raise ValueError(self.info)
            self.id = 0
            return self
        except BaseException:
            self.__exit__()
            raise

    def query(self, text):
        self.id += 1
        payload = json.dumps(dict(id=self.id, text=text, mode="all", sort="time", desc=True,
                                  pinyin=False, case=False, path=False, regex=False),
                             ensure_ascii=False, separators=(',', ':')).encode('utf8')+b'\n'
        start = clock()
        self.proc.stdin.write(payload)
        self.proc.stdin.flush()
        data = self.proc.stdout.readline()
        elapsed = clock() - start
        obj = json.loads(data)
        if obj.get("id") != self.id or obj.get("type") != "page" or obj.get("start") != 0:
            raise ValueError(obj)
        rows = [[p+n, -1 if kind=="folder" else size, t] for n,p,kind,size,t in obj["rows"]]
        return dict(ns=elapsed, parsed_ns=clock()-start, total=obj["count"], rows=rows)

    def __exit__(self,*args):
        self.proc.stdin.close()
        try:
            self.proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.proc.terminate()
            self.proc.wait(timeout=5)
        self.proc.stdout.close()


def stats(recs):
    result = {"n":len(recs)}
    for key in ("focus", "everything"):
        times = sorted(r[key+"_ns"]/1e6 for r in recs)
        result[key+"_p50"] = statistics.median(times)
        result[key+"_p95"] = times[math.ceil(.95*len(times))-1]
    return result


def compare(args):
    groups = GROUPS
    if args.software:
        from software import GROUPS as groups
    queries = [(name,q) for name,terms in groups.items() for q in terms]
    path = args.efu.resolve()
    if not path.exists():
        path.parent.mkdir(parents=True,exist_ok=True)
        if args.software:
            import software
            software.make(path)
        else:
            make(path)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    records = []
    errors = []
    rng = random.Random(SEED)
    with contextlib.ExitStack() as stack:
        # Read the EFU for its checksum before either launch so that both can
        # benefit from the same Windows file-system cache. No prior DB reused.
        servers = {"focus":Focus(path, args.focus), "everything":Everything(path, exe=args.everything)}
        order = list(servers)
        if args.everything_first:
            order.reverse()
        for name in order:
            s = stack.enter_context(servers[name])
            print(name, 'startup(ms)', round(s.startup_ns/1e6,2), flush=True)
        f, e = servers["focus"], servers["everything"]
        if not (e.fast_date_modified_sort and e.index_size and e.index_date_modified):
            raise ValueError("Everything fast sort or indexed attributes unavailable")
        def pair(text, focus_first):
            ev = lambda: e.query(text, sort="time", limit=LIMIT, files_only=False)
            if focus_first:
                x,y = f.query(text),ev()
            else:
                y,x = ev(),f.query(text)
            same = (x["total"]==y["total"] and x["rows"]==y["rows"]
                    and len(x["rows"])==min(x["total"], LIMIT))
            return x,y,same
        a,b,ok = pair("", True)
        print(f.info, e.version, 'Everything records:', b['total'], flush=True)
        if not ok or a['total'] != f.info['records']:
            raise ValueError("Empty search differs. Check implicit directories and sort options.")
        start = clock()
        for iteration in range(-args.warmup,args.rounds):
            seq = list(enumerate(queries))
            rng.shuffle(seq)
            for pos,(k,(group,q)) in enumerate(seq):
                first = (iteration+k)%2==0
                x,y,same=pair(q, first)
                if not same:
                    errors.append((iteration,group,q,x['total'],y['total']))
                    if len(errors)<=4:
                        print('Mismatch', errors[-1],flush=True)
                if iteration < 0:
                    continue
                records.append(dict(round=iteration+1,order=pos+1,case=k,group=group,query=q,
                    first='focus' if first else 'everything',hits=x['total'],everything_hits=y['total'],
                    match=int(same),focus_ns=x['ns'],everything_ns=y['ns'],
                    focus_parsed_ns=x['parsed_ns'],everything_parsed_ns=y['parsed_ns']))
            print(f"round {iteration+1}/{args.rounds}  elapsed {(clock()-start)/1e9:.1f}s",flush=True)
        info = dict(date=datetime.date.today().isoformat(), cpu=cpu(),
                    os="Windows "+platform.win32_ver()[0]+" ("+platform.version()+") x64",
                    focus=f.info["version"],everything=e.version,records=a['total'],sha256=sha,
                    limit=LIMIT,rounds=args.rounds,warmup=args.warmup,seed=SEED,sorted=True,
                    attempts=len(records),index_ms={k:s.startup_ns/1e6 for k,s in servers.items()},
                    rss_mb={k:working_mb(s.pid) for k,s in servers.items()},launch_order=order,
                    index_bytes=f.info['index_bytes'])
        info["pass"] = sum(r["match"] for r in records)
    info["groups"] = [{"group":group,**stats([r for r in records if group=="all" or r["group"]==group])}
                      for group in [*groups,"all"]]
    info["queries"] = []
    for k,(g,q) in enumerate(queries):
        recs = [r for r in records if r["case"]==k]
        info["queries"].append(dict(group=g,query=q,hits=recs[0]["hits"],**stats(recs)))
    info["notes"] = [
        "同一份确定性生成的 UTF-8 EFU 清单。默认样本含 100 万个虚构文件，两端均补齐盘符和父目录，未读取用户文件名。样本采用重复词组、编号、随机十六进制片段及扩展名，真实文件名的分布可能不同。",
        "常驻进程逐条请求。Focus 使用标准管道和 JSON，调用桌面版同一个搜索线程。Everything 使用 QUERY2W 和 WM_COPYDATA，已确认索引大小、修改时间并开启修改日期快速排序。传输协议不同，结果不等同于纯计算时间。",
        "两端均按修改时间降序查询，不区分大小写，不匹配路径，关闭拼音。发送请求前已完成请求编码，计时结束于收到完整原始回包，排除 Python 逐项解析、窗口绘制及键盘输入。",
        f"每轮用种子 {SEED} 打乱请求，每个用例交替由两端先发。前缀组指不同长度的独立查询，并非连续打字的帧率。P50 为中位数，P95 采用最近秩。汇总按全部原始请求计算，不对各词的倍数求平均。",
        "启动计时从启动进程到首次就绪信号。预先计算清单哈希使两端均能受益于系统文件缓存。工作集是测试末进程占用的物理内存快照，按 1 MB 等于 100 万字节计。Focus 命令行进程不含图形界面，Everything 使用独立后台实例。",
        "结果覆盖按修改时间降序的文件名子串、通配符、扩展名和组合筛选。未测 NTFS 全盘冷扫描、变更高峰、正则、内容搜索、拼音、其他排序、GUI 或热键响应，不推断这些场景的性能。"
    ]
    if args.software:
        info["corpus_label"]="条 Windows 组件清单记录"
        info["notes"][0]="来源为本机 Windows 的 System32 和 WinSxS，保留可打印 ASCII 文件名和重复频率，跳过重解析点与不可读目录，不读取文件内容。目录、大小与时间均为模拟值。两端补全虚拟父级目录后按相同规则检索。"
    else:
        info["corpus_label"]="条合成清单记录"
    info["files"]=sum(1 for _ in path.open("rb"))-1
    info["notes"].insert(1,f'清单含 {info["files"]:,} 个文件名，另有 {info["records"]-info["files"]:,} 条自动补全的目录和盘符。每个文件的修改时间都不同。逐次核对命中总数，以及前 160 项的顺序、路径、大小和修改时间，未逐个比较其余页。')
    target = args.out
    target.mkdir(parents=True,exist_ok=True)
    with (target/'samples.csv').open('w',encoding='utf-8-sig',newline='') as fp:
        w = csv.DictWriter(fp,fieldnames=list(records[0]))
        w.writeheader()
        w.writerows(records)
    (target/'summary.json').write_text(json.dumps(info,ensure_ascii=False,indent=2),encoding='utf-8')
    (target/'report.html').write_text(render(info),encoding='utf-8')
    print(json.dumps(info['groups'],ensure_ascii=False,indent=2),flush=True)
    print('matched',info["pass"],'of',info["attempts"],'rss',info["rss_mb"])
    if errors:
        raise SystemExit(f"{len(errors)} failed comparisons (including warmup).")


if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--efu",type=Path,required=True)
    p.add_argument("--focus",type=Path,default=ROOT/'dist'/'focus-query.exe')
    p.add_argument("--everything",type=Path)
    p.add_argument("--software",action="store_true")
    p.add_argument("--everything-first",action="store_true")
    p.add_argument("--out",type=Path,required=True)
    p.add_argument("--rounds",type=int,default=20)
    p.add_argument("--warmup",type=int,default=2)
    args=p.parse_args()
    if args.rounds<1 or args.warmup<0:
        p.error("rounds > 0 and warmup >= 0 required")
    compare(args)

