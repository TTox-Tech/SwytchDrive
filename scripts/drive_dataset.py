#!/usr/bin/env python3
"""Offline synthetic Drive fixture. No network, AI, credentials or account access."""
import argparse, csv, hashlib, json, os, shutil, subprocess, sys, wave
from pathlib import Path
try:
    import numpy as np
    from PIL import Image, ImageDraw
    from docx import Document
    from openpyxl import Workbook
    from reportlab.pdfgen.canvas import Canvas
except ImportError:
    runtime = Path.home()/".cache/codex-runtimes/codex-primary-runtime/dependencies/python/bin/python"
    if not runtime.is_file() or Path(sys.executable) == runtime:
        sys.exit("Requires numpy pillow python-docx openpyxl reportlab and ffmpeg.")
    os.execv(runtime, [str(runtime), *sys.argv])

TREE = [
    ("Personal/Family Photos", "Birthdays"), ("Travel/India", "Goa"),
    ("Office/Client Projects", "Project Lotus"), ("Finance/Accounts", "Receipts"),
    ("Education/Courses", "Workshop"), ("WhatsApp Media", "Family Group"),
    ("Projects/Design", "Portfolio"), ("Personal/परिवार", "यादें"),
    ("Backups/Phone", "Camera Roll"), ("Shared/Team", "Events")]
BUDGET = 50_000_000

def batch(folder, i):
    seed = 901+i
    rng = np.random.default_rng(seed)
    title = f"Sample collection {i+1:03}"
    for sub in ("Photos", "Videos", "Voice notes", "Documents/Reports", "Documents/Notes", "Spreadsheets", "Exports"):
        (folder/sub).mkdir(parents=True,exist_ok=True)
    for n in range(40):
        # Synthetic test frames, not downloaded photographs.
        pixels = rng.integers(0,256,(720,1280),dtype=np.uint8)
        image = Image.fromarray(pixels).convert("RGB")
        draw = ImageDraw.Draw(image)
        draw.rectangle((0,0,1280,160),fill=(50,80+i,n*5))
        draw.text((32,50), f"{title}   /   IMG_{n:04}",fill="white",font_size=36)
        image.save(folder/"Photos"/f"IMG_{n:04}.jpg",quality=74)
    for n in range(2):
        subprocess.run(["ffmpeg","-nostdin","-loglevel","error","-n","-f","lavfi","-i",
            "testsrc2=size=1280x720:rate=24","-t","12","-vf",f"hue=h={2*i+n}",
            "-c:v","libx264","-preset","veryfast","-threads","2","-b:v","4600k",
            "-maxrate","5000k","-bufsize","2500k","-pix_fmt","yuv420p",
            str(folder/"Videos"/f"VID_{n+1:02}.mp4")],check=True)
    for n in range(15):
        label=f"{title} / Report {n+1}"
        pdf=Canvas(str(folder/"Documents/Reports"/f"Report {n+1:02}.pdf"),pagesize=(595,842))
        pdf.setTitle(label)
        pdf.setFont("Helvetica-Bold",20)
        pdf.drawString(48,770,label)
        pdf.drawString(48,724,"Synthetic migration sample")
        pdf.drawImage(str(folder/"Photos"/f"IMG_{n:04}.jpg"),48,390,490,276)
        pdf.save()
    for n in range(12):
        doc=Document()
        doc.add_heading(f"{title} / Meeting {n+1}",0)
        doc.add_paragraph("Synthetic notes for folder, checksum and copy verification.")
        doc.add_paragraph("Reference "+str(seed*100+n))
        doc.save(folder/"Documents/Notes"/f"Meeting notes {n+1:02}.docx")
    for n in range(8):
        wb=Workbook(write_only=True)
        sheet=wb.create_sheet("Sample expenses")
        sheet.append(["Collection","Receipt","Amount"])
        for row in range(200):
            sheet.append([title, n*200+row, int(rng.integers(1,10000))])
        wb.save(folder/"Spreadsheets"/f"Expenses {n+1:02}.xlsx")
    for n in range(6):
        prefix=folder/"Exports"/f"Summary {n+1:02}"
        prefix.with_suffix(".txt").write_text(f"{title} - Test {n} - नमस्ते\n",encoding="utf8")
        prefix.with_suffix(".json").write_text(json.dumps(dict(batch=i,number=n,title=title)))
        with prefix.with_suffix(".csv").open("w", newline="") as f:
            csv.writer(f).writerows([["batch","sample"],[i,n]])
    # Adjust PCM duration to hit the byte budget without invalid file padding.
    left=BUDGET-sum(p.stat().st_size for p in folder.rglob("*") if p.is_file())-5*44
    if left<10: raise RuntimeError("Encoded media exceeded the batch budget")
    if left%2:
        with (folder/"Exports/Summary 01.txt").open("ab") as f: f.write(b"\n")
        left-=1
    frames,extra=divmod(left//2,5)
    for n in range(5):
        tone=(1200*np.sin(2*np.pi*(220+i*5+n)*np.arange(44100)/44100)).astype("<i2").tobytes()
        with wave.open(str(folder/"Voice notes"/f"Audio {n+1:02}.wav"),"wb") as w:
            w.setparams((1,2,44100,0,"NONE","NONE"))
            remaining=frames+int(n<extra)
            while remaining:
                count=min(44100,remaining)
                w.writeframesraw(tone[:2*count])
                remaining-=count

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sample",action="store_true",help="100 files, 50 MB")
    parser.add_argument("--output",type=Path,default=Path.home())
    args=parser.parse_args()
    count=1 if args.sample else 100
    base=args.output.expanduser().resolve()
    if not shutil.which("ffmpeg"):sys.exit("ffmpeg is required")
    if shutil.disk_usage(base).free < count*BUDGET+1_000_000_000:sys.exit("Insufficient disk space")
    root=base/("Drive-Pilot-50MB" if args.sample else "Drive-Pilot-5GB")
    manifest=root.with_suffix(".sha256")
    if root.exists() or manifest.exists():sys.exit(f"Already exists: {root} or its manifest. Choose another --output directory.")
    root.mkdir(mode=0o700)
    print("Creating",root,flush=True)
    with manifest.open("x",encoding="utf8") as log:
        for i in range(count):
            path,event=TREE[i%10]
            folder=root/path/str(2021+i//20)/f"{event} - {1+i//10%2:02}"
            batch(folder,i)
            files=sorted(p for p in folder.rglob("*") if p.is_file())
            if len(files)!=100 or sum(p.stat().st_size for p in files)!=BUDGET:
                sys.exit(f"Size/count mismatch in {folder}")
            for p in files:
                digest=hashlib.sha256(p.read_bytes()).hexdigest()
                print(f"{digest}  {p.relative_to(base).as_posix()}",file=log)
            log.flush()
            print(f"{(i+1)*100:,} files | {(i+1)*50:,} MB",flush=True)
    print("Done. Upload only",root,"\nKeep locally:",manifest)
if __name__=="__main__":
    main()
