"""Make a separate EFU with actual software basenames and fictitious metadata.

The source folders are Windows components only. Paths are replaced with
sequential buckets. No access to file contents or user home directories.
"""
import os
from pathlib import Path
import stat
import sys

GROUPS = {
    "short": ["a","e","s","c","1","8","32","64","en","nt","ui","ms","er","se","co","on"],
    "type": [".dll",".exe",".mui",".sys",".inf",".cat",".xml",".man",".ttf",".png",".dat",".manifest"],
    "word": ["windows","microsoft","network","system","service","update","driver","client",
             "configuration","event","management","server","kernel","terminal","settings","package",
             "resources","print","display","runtime","framework","shell","image","control"],
    "rare": ["user32","kernel32","notepad","explorer","conhost","calc.exe","winhttp","example-zero-3b1f"],
    "typing": ["wi","win","wind","windo","window","windows","micro","micros","microso","microsof","microsoft"],
    "filters": ["*.dll","*.exe","*.mui","ext:dll","ext:exe;sys","ext:png;xml","file: win","windows !server","system .dll","microsoft windows"]
}

def names(roots):
    items=[]
    for root in roots:
        stack = [root]
        while stack:
            try:
                with os.scandir(stack.pop()) as it:
                    for e in it:
                        try:
                            if e.stat(follow_symlinks=False).st_file_attributes&stat.FILE_ATTRIBUTE_REPARSE_POINT:
                                continue
                            if e.is_dir(follow_symlinks=False):
                                stack.append(e.path)
                            elif e.name.isascii() and e.name.isprintable():
                                items.append(e.name)
                        except OSError:
                            pass
            except OSError:
                pass
    return sorted(items,key=lambda n:(n.lower(),n))

def make(path):
    windows=Path(os.environ["SystemRoot"])
    files=names([windows/"System32",windows/"WinSxS"])
    # A different virtual parent for each duplicate name preserves real repetition
    # without changing the searchable basenames or leaking the original path.
    with open(path,"w",encoding="utf-8",newline="",buffering=1024*1024) as f:
        f.write("Filename,Size,Date Modified,Date Created,Attributes\r\n")
        # Within a bucket, sorted case-insensitive twins are placed in unique slots.
        seen={}
        for i,name in enumerate(files):
            if i%100==0:seen={}
            repeat=seen.get(name.lower(),0)
            seen[name.lower()]=repeat+1
            folder=f"b{i//100:05d}"
            if repeat:folder+=f"r{repeat:03d}"
            dt=133690000000000000+(i*7919%10_000_000)*10_000_000
            f.write(f'"Z:\\Bench\\{folder}\\{name}",{i+1},{dt},{dt},32\r\n')
    return len(files)

if __name__=="__main__":
    print(make(sys.argv[1]))

