"""Deterministic fictitious EFU, no disk enumeration or user data."""
import sys
from pathlib import Path

WORDS = (
    'analysis report invoice ledger quarterly design meeting slides backup notes '
    'accounting customer import export user changelog snapshot archive diagram '
    'frame thumbnail background photo movie footage desktop logo page template '
    'audio mix sample track font palette event travel family holiday portrait '
    'README package config module component settings index service server client '
    'cache engine search window manifest build release debug setup data static '
    'network driver kernel runtime source binary render controller interaction sdk '
    'budget contract planning project review handoff monitor telemetry guide '
    '报告 合同 预算 产品 会议纪要 发票 设计稿 汇总 研究 测试 数据 周报 '
    '项目 清单 旅行 照片 备份 截图 计划 文档 需求 签收单 客户 回访'
).split()
EXT = ('txt pdf jpg png json log rs html js ts csv md xlsx docx mp4 zip dll exe '
       'py css xml psd wav sql mp3 mov rar webp conf tmp png txt pdf jpg json js').split()
# Categories and queries are fixed before measurement. They are never sent at index time.
GROUPS = {
    'short': ['a','e','i','o','x','0','1','7','ab','er','de','in','re','js','st','02'],
    'type': ['.pdf','.exe','.dll','.zip','.json','.md','.jpg','.mp4','.docx','.rs','.csv','.txt'],
    'word': ['report','config','backup','design','index','customer','README','img','cache','invoice','ledger','settings','release','monitor','meeting','manifest','search','sample','project','runtime'],
    'zh': ['报','计','文','项目','报告','预算','合同','数据','设计稿','截图','会议纪要','签收单'],
    'rare': ['000037','009531','0000421','0752325','918243','309174','abcdef012345','不存在的条目'],
    'typing': ['pr','pro','proj','proje','projec','project','mo','mon','moni','monit','monito','monitor'],
    "filters": ["*.pdf","*.txt","*.jpg","ext:png","ext:jpg;png","ext:docx;pdf","file: report","backup !data","report .pdf","project design"],
}
def mix64(x):
    x=(x^(x>>30))*0xbf58476d1ce4e5b9&0xffffffffffffffff
    x=(x^(x>>27))*0x94d049bb133111eb&0xffffffffffffffff
    return x^(x>>31)

def make(path, count=1_000_000):
    if not 1 <= count <= 5_000_000:
        raise ValueError('Count must be 1..5000000')
    with open(path,'w',newline='',encoding='utf-8',buffering=2**20) as f:
        f.write('Filename,Size,Date Modified,Date Created,Attributes\r\n')
        for i in range(count):
            z=mix64(i+0xA1C310)
            a=WORDS[z%len(WORDS)]
            b=WORDS[(z>>16)%len(WORDS)]
            ext=EXT[(z>>32)%len(EXT)]
            size=1+((z>>24)%64_000_000)
            # Unique whole-second timestamps. 7919 is coprime with 10,000,000.
            dt=133690000000000000+(i*7919%10_000_000)*10_000_000
            p=fr'Z:\FocusBench\group{i//10000:03}\set{i//100%100:02}\{a}-{b}_{i:07}_{z>>40:06x}.{ext}'
            f.write(f'"{p}",{size},{dt},{dt},32\r\n')
    return Path(path)

if __name__=='__main__':
    make(Path(sys.argv[1]),int(sys.argv[2]) if len(sys.argv)>2 else 1_000_000)

