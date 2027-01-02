#!/usr/bin/env python3
"""Compares the memory used by Leaf, Stem or Petal, LibreOffice, OnlyOffice and the Craft apps with the same documents. See README.md.
Works on copies, with empty profiles, inside one temporary folder that it deletes at the end. Sends nothing anywhere."""
import argparse, ctypes, ctypes.util, glob, html, json, os, re, shutil, signal, statistics, subprocess, sys, tempfile, time, zipfile
HERE=os.path.dirname(os.path.abspath(__file__)); HOME=os.path.expanduser("~"); UID=os.getuid(); LO="org.libreoffice.LibreOffice"
# Name, command, Flatpak and arguments of each app, by file type. The first two are needed; the others are measured if installed.
OO=("OnlyOffice","onlyoffice-desktopeditors","org.onlyoffice.desktopeditors",[])
KINDS=[((".docx",".odt",".doc",".rtf"),[("Leaf","leaf","io.github.frandavid100.leaf",[]),("Writer","soffice",LO,["--writer"]),OO,("WordCraft","wordcraft","ai.storyteller.wordcraft",[])]),
 ((".xlsx",".ods",".xls",".csv"),[("Stem","stem","io.github.frandavid100.stem",[]),("Calc","soffice",LO,["--calc"]),OO,("GridCraft","gridcraft","ai.storyteller.gridcraft",[])]),
 ((".pptx",),[("Petal","petal","io.github.frandavid100.petal",[]),("Impress","soffice",LO,["--impress"]),OO,("DeckCraft","deckcraft","ai.storyteller.deckcraft",[])])]
EXPECTED={"Leaf":"0.1.0-beta.4","Stem":"0.2.0-beta.2","Petal":"0.1.0-beta.7"}     # with an older version, the test asks to update it
BUSY={"leaf","stem","petal","soffice.bin","DesktopEditors","wordcraft","gridcraft","deckcraft"}
HELPERS={"bwrap","flatpak","xdg-dbus-proxy","flatpak-bwrap","sh","dbus-launch","dbus-daemon"}
T={"en":dict(other="You have {} {}, and this test was prepared for {}. Yours is older: update it first.",close="Close {} first, then run this again.",miss="{} was not found. Install it, or say where it is with --path NAME=PATH.",plan="Documents: {}. Rounds: {}. Time: about {} minutes. Windows will open and close by themselves; please don't use the computer meanwhile.",warm="Opening each app once before measuring…",doc="Document",own="Your document {}",card="graphics card",note="Median memory in MiB (Pss of all the app's processes, plus graphics card memory where the driver reports it).",nocard="Your graphics driver doesn't report its memory per app, so it isn't included.",saved="Saved:",nodoc="No documents to measure.",open="After opening",scroll="After going through it all",typed="After typing",edit="After changing a cell",present="During the slide show",x11="--work needs an X11 session, because Wayland doesn't let a program press keys in another. Without it, memory is measured after opening."),
"es":dict(other="Tienes {} {}, y esta prueba se preparó para la {}. La tuya es anterior: actualízala antes.",close="Cierra antes {}, y vuelve a lanzar la prueba.",miss="No encuentro {}. Instálalo o indica dónde está con --path NOMBRE=RUTA.",plan="Documentos: {}. Rondas: {}. Tiempo: unos {} minutos. Se abrirán y cerrarán ventanas solas; mientras tanto, no uses el ordenador.",warm="Abro cada app una vez antes de medir…",doc="Documento",own="Tu documento {}",card="tarjeta gráfica",note="Mediana de la memoria en MiB (Pss de todos los procesos de la app, más la memoria de la tarjeta gráfica si el controlador la da).",nocard="El controlador de tu tarjeta gráfica no dice cuánta memoria usa cada app, así que no está incluida.",saved="Guardado:",nodoc="No hay documentos que medir.",open="Al abrir",scroll="Tras recorrerlo entero",typed="Tras escribir",edit="Tras cambiar una celda",present="Al presentar",x11="--work necesita una sesión X11, porque Wayland no deja que un programa pulse teclas en otro. Sin esa opción se mide la memoria al abrir."),
"de":dict(other="Du hast {} {}; dieser Test wurde für {} vorbereitet. Deine Version ist älter: aktualisiere sie zuerst.",close="Schließe zuerst {} und starte den Test dann erneut.",miss="{} wurde nicht gefunden. Installiere es oder gib den Pfad mit --path NAME=PFAD an.",plan="Dokumente: {}. Durchgänge: {}. Dauer: etwa {} Minuten. Fenster öffnen und schließen sich von selbst; bitte benutze den Computer so lange nicht.",warm="Jede App wird vor dem Messen einmal geöffnet…",doc="Dokument",own="Dein Dokument {}",card="Grafikkarte",note="Median des Speichers in MiB (Pss aller Prozesse der App, plus Speicher der Grafikkarte, falls der Treiber ihn meldet).",nocard="Dein Grafiktreiber meldet den Speicher nicht pro App, daher ist er nicht enthalten.",saved="Gespeichert:",nodoc="Keine Dokumente zum Messen.",open="Nach dem Öffnen",scroll="Nach dem Durchblättern",typed="Nach dem Tippen",edit="Nach dem Ändern einer Zelle",present="Während der Präsentation",x11="--work braucht eine X11-Sitzung, weil Wayland keinem Programm erlaubt, in einem anderen Tasten zu drücken. Ohne die Option wird nach dem Öffnen gemessen.")}
def older(a,b):
    """Whether version a comes before b: 0.1.0-alpha.9 < 0.1.0-beta.2 < 0.1.0-beta.10 < 0.1.0 < 0.2.0-beta.1. Unknown forms do not."""
    k=[re.match(r"(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.(\d+))?",v) for v in (a,b)]
    return all(k) and (lambda x,y:x<y)(*[(*map(int,m.group(1,2,3)),m[4] or "z",int(m[5] or 0)) for m in k])
def read(p):
    try: return open(p,errors="replace").read()
    except OSError: return ""
def out(*c):
    try: return subprocess.run(c,capture_output=True,text=True,timeout=30).stdout.strip()
    except (OSError,subprocess.SubprocessError): return ""
def flatpak(i): return bool(shutil.which("flatpak")) and bool(out("flatpak","info","--show-commit",i))
def mine():
    for d in glob.glob("/proc/[0-9]*"):
        try:
            if os.stat(d).st_uid==UID: yield int(d[6:]),read(d+"/comm").strip()
        except OSError: pass
def sid(p):
    s=read(f"/proc/{p}/stat").rpartition(")")[2].split(); return int(s[3]) if len(s)>3 and s[0]!="Z" else 0     # not those already closed
def fid(p):
    m=re.search(r"^name=(.+)$",read(f"/proc/{p}/root/.flatpak-info"),re.M); return m and m[1]
def processes(leader,ident): return [p for p,n in mine() if n not in HELPERS and (sid(p)==leader or (ident and fid(p)==ident))]
def running(names,idents): return any(sid(p) and (n in names or (i:=fid(p)) and i in idents) for p,n in mine())
def size(v):
    n=v.split(); return int(n[0])*{"KiB":1,"MiB":1024,"GiB":1048576}.get(n[1] if len(n)>1 else "",1/1024)/1024 if n and n[0].isdigit() else 0
def memory(pids):
    pss=0; cards={}; card3d=False
    for p in pids:
        pss+=sum(int(l.split()[1]) for l in read(f"/proc/{p}/smaps_rollup").splitlines() if l.startswith("Pss:"))/1024
        for f in glob.glob(f"/proc/{p}/fd/*"):
            try: card3d|=os.readlink(f).startswith(("/dev/dri/","/dev/nvidia"))
            except OSError: pass
        for f in glob.glob(f"/proc/{p}/fdinfo/*"):
            t=dict(l.split(":",1) for l in read(f).splitlines() if l.startswith("drm-") and ":" in l)
            if "drm-client-id" not in t: continue
            r={}
            for kind in ("memory","resident"):       # the same areas under their old and new names
                for k,v in t.items():
                    if k.startswith(f"drm-{kind}-"): r[k.split("-",2)[2]]=size(v)
            cards[t.get("drm-pdev"),t["drm-client-id"].strip()]=r
    return dict(pss=round(pss,1),card=round(sum(sum(r.values()) for r in cards.values()),1),uses_card=card3d,card_reported=any(cards.values()))
def cpu(pids):
    t=0
    for p in pids:
        s=read(f"/proc/{p}/stat").rpartition(")")[2].split(); t+=int(s[11])+int(s[12]) if len(s)>12 else 0
    return t/os.sysconf("SC_CLK_TCK")
def settle(get,least=5,most=90):
    """Until the app has been almost idle for 3 seconds; after 20, a blinking cursor and the like are accepted."""
    t0=time.time(); last=cpu(get()); calm=0
    while time.time()-t0<most and (calm<3 or time.time()-t0<least):
        time.sleep(1); c=cpu(get()); calm=calm+1 if 0<=c-last<(0.08 if time.time()-t0<20 else 0.3) else 0; last=c
class Keys:
    def __init__(s):
        s.x=ctypes.CDLL(ctypes.util.find_library("X11")); s.t=ctypes.CDLL(ctypes.util.find_library("Xtst"))
        s.x.XOpenDisplay.restype=ctypes.c_void_p; s.x.XStringToKeysym.restype=ctypes.c_ulong; s.d=ctypes.c_void_p(s.x.XOpenDisplay(None))
        if not s.d: raise OSError
    def press(s,names,times=1,wait=0.03):
        c=[s.x.XKeysymToKeycode(s.d,ctypes.c_ulong(s.x.XStringToKeysym(n.encode()))) for n in names.split("+")]
        for _ in range(times):
            for k,down in [(k,1) for k in c]+[(k,0) for k in c[::-1]]: s.t.XTestFakeKeyEvent(s.d,k,down,ctypes.c_ulong(0))
            s.x.XFlush(s.d); time.sleep(wait)
def work(keys,app,doc,n,say):
    """Goes through the document and edits it with the keyboard, the same in every app. say(phase) measures."""
    ext=os.path.splitext(doc)[1].lower()
    if ext in KINDS[0][0]:
        keys.press("Next",min(2000,(n or 100)*4)); say("scroll")
        for _ in range(20): keys.press("a",9,.05); keys.press("space",1,.05)
        say("typed")
    elif ext in KINDS[1][0]:
        keys.press("Next",min(1000,(n or 9000)//25+3)); say("scroll")
        keys.press("Control_L+Home",1,.5); keys.press("Right",1,.5)     # B1, which every other cell depends on in 05-chained-formulas
        for k in ("2","0","0","0","Return"): keys.press(k,1,.1)
        say("edit")
    else:
        if app=="OnlyOffice": keys.press("Escape",1,1)     # its warning about links to other files
        keys.press("Next",n or 20,.2); say("scroll")
        keys.press("Tab",1,.5); keys.press("F2",1,.5)     # the title of the last slide
        for _ in range(6): keys.press("a",9,.05); keys.press("space",1,.05)
        say("typed"); keys.press("Escape",2,.5); keys.press("Control_L+F5" if app=="OnlyOffice" else "F5",1,4)
        keys.press("Next",max(1,min(15,(n or 10)-2)),.7); say("present",15); keys.press("Escape",1,1)
XCU='<?xml version="1.0" encoding="UTF-8"?><oor:items xmlns:oor="http://openoffice.org/2001/registry">'+''.join(f'<item oor:path="/org.openoffice.{p}"><prop oor:name="{n}" oor:op="fuse"><value>{v}</value></prop></item>' for p,n,v in (("Office.Common/Misc","FirstRun","false"),("Office.Common/Misc","ShowTipOfTheDay","false"),("Setup/Product","ooSetupLastVersion","99.9")))+'</oor:items>'
class App:
    def __init__(s,name,command,ident,given,args=()):
        s.name,s.ident,s.args=name,None,list(args); s.office=ident==LO; s.version="?"
        if given and os.path.exists(given): s.cmd=[os.path.abspath(given)]
        elif given: s.cmd,s.ident=[],given
        elif flatpak(ident): s.cmd,s.ident=[],ident
        elif shutil.which(command): s.cmd=[command]
        else: s.cmd=None; return
        i=out("flatpak","info",s.ident) if s.ident else ""; m=re.search(r"Version: *(\S+)",i)
        where=out("flatpak","info","--show-location",s.ident)+"/files" if s.ident else os.path.dirname(os.path.dirname(os.path.realpath(shutil.which(s.cmd[0]) or s.cmd[0])))
        info="".join(read(f) for f in sorted(glob.glob(where+f"/share/metainfo/*{command}*.xml"))); rel=re.search(r'<release\b[^>]*\bversion="([^"]+)"',info)
        asked=re.search(r"\d+\.\d+[\w.~-]*",out(s.cmd[0],"--version")) if s.office and s.cmd else None
        s.version=m[1] if m else asked[0] if asked else rel[1] if rel else "?"
        s.kind="Flatpak" if s.ident else "system package or file"
    def profile(s,base):
        h=os.path.join(base,"profile-"+s.name); u=os.path.join(h,"office","user"); os.makedirs(u,exist_ok=True)
        if s.office: open(u+"/registrymodifications.xcu","w").write(XCU)
        return h
    def start(s,doc,home,base):
        env=dict(os.environ,HOME=home,FLATPAK_USER_DIR=os.environ.get("FLATPAK_USER_DIR",HOME+"/.local/share/flatpak"))
        for k in ("XDG_CONFIG_HOME","XDG_DATA_HOME","XDG_CACHE_HOME","XDG_STATE_HOME"): env.pop(k,None)
        extra=["--norestore","--nologo",f"-env:UserInstallation=file://{home}/office"]+s.args+(["--infilter=Text - txt - csv (StarCalc):44,34,76,1"] if doc.endswith(".csv") else []) if s.office else []
        c=(["flatpak","run",f"--filesystem={base}",s.ident] if s.ident else s.cmd)+(extra or s.args)+[doc]
        return subprocess.Popen(c,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
def stop(get):
    for sg in (signal.SIGTERM,signal.SIGKILL):
        for p in get():
            try: os.kill(p,sg)
            except OSError: pass
        for _ in range(20):
            if not get(): time.sleep(1); return     # time for the session bus to notice, or the next start may fail
            time.sleep(.2)
def pages(f):
    """Pages, slides, or rows of the first sheet."""
    e=os.path.splitext(f)[1].lower()
    try:
        if e==".csv": return sum(1 for _ in open(f,"rb"))
        z=zipfile.ZipFile(f); rd=lambda n:z.read(n).decode()
        if e==".xlsx": return int(re.search(r'<dimension ref="[^"]*?(\d+)"',rd("xl/worksheets/sheet1.xml"))[1])
        if e==".ods": return sum(min(int((re.search(r'rows-repeated="(\d+)"',r) or [0,1])[1]),1000) for r in re.findall(r"<table:table-row[^>]*>",rd("content.xml").split("</table:table>")[0]))
        if e==".odp": return len(re.findall(r"<draw:page ",rd("content.xml")))
        if e==".pptx": return sum(bool(re.fullmatch(r"ppt/slides/slide\d+\.xml",n)) for n in z.namelist())
        if e==".odt": return int(re.search(r'page-count="(\d+)"',rd("meta.xml"))[1])
        return int(re.search(r"<Pages>(\d+)",rd("docProps/app.xml"))[1])
    except Exception: return None
def measure(app,doc,home,base,keys,n):
    run=tempfile.mkdtemp(dir=base); h=os.path.join(run,"home"); shutil.copytree(home,h,symlinks=True)
    d=shutil.copy(doc,os.path.join(run,"document"+os.path.splitext(doc)[1])); P=app.start(d,h,base); get=lambda:processes(P.pid,app.ident); r={}
    try:
        settle(get); r["open"]=memory(get())
        if not r["open"]["pss"]: raise RuntimeError("—")     # it closed by itself
        if keys:
            def say(ph,most=90): settle(get,5,most); r[ph]=memory(get())
            work(keys,app.name,doc,n,say)
    finally:
        stop(get)
        try: P.wait(5)
        except subprocess.TimeoutExpired: pass
        shutil.rmtree(run,ignore_errors=True)
    return r
def machine():
    m=lambda p,f:(re.search(p,read(f),re.M) or [0,"?"])[1].strip().strip('"')
    c=[l.split(": ",1)[-1] for l in out("lspci").splitlines() if any(x in l for x in ("VGA","3D controller","Display controller"))]
    return dict(system=m(r"^PRETTY_NAME=(.*)","/etc/os-release"),session=os.environ.get("XDG_SESSION_TYPE","?"),processor=m(r"^model name\s*: (.*)","/proc/cpuinfo"),
        memory_gib=round(int(m(r"^MemTotal:\s*(\d+)","/proc/meminfo"))/1048576),graphics=c,graphics_driver=sorted({os.path.basename(os.path.realpath(x)) for x in glob.glob("/sys/class/drm/renderD*/device/driver")}))
def main():
    lang=next((l[:2] for k in ("LC_ALL","LC_MESSAGES","LANG") if (l:=os.environ.get(k))),"en")
    a=argparse.ArgumentParser(description=__doc__.split("\n")[0]); a.add_argument("files",nargs="*",help="your own documents (default: those in documents/)")
    a.add_argument("--rounds",type=int,default=3); a.add_argument("--work",action="store_true",help="also measure after scrolling and typing (X11 only)")
    a.add_argument("--apps",help="which ones, separated by commas: leaf,writer,onlyoffice,wordcraft (default: all that are installed)")
    a.add_argument("--path",action="append",default=[],metavar="NAME=PATH",help="where an app is, or its Flatpak identifier")
    a.add_argument("--language",choices=T,default=lang if lang in T else "en"); a.add_argument("--output",default=os.getcwd()); o=a.parse_args(); t=T[o.language]
    files=[os.path.abspath(f) for f in o.files] or sorted(glob.glob(HERE+"/documents/*.*")); own=bool(o.files)
    kind=next((k for k in KINDS if files and os.path.splitext(files[0])[1].lower() in k[0]),None)
    files=[f for f in files if kind and os.path.isfile(f) and os.path.splitext(f)[1].lower() in kind[0]]
    if not files: sys.exit(t["nodoc"])
    if o.work and (os.environ.get("XDG_SESSION_TYPE")=="wayland" or not os.environ.get("DISPLAY")): sys.exit(t["x11"])
    keys=Keys() if o.work else None
    where={k.lower():v for k,_,v in (x.partition("=") for x in o.path)}; want=[x.strip().lower() for x in (o.apps or "").split(",") if x.strip()]
    apps=[App(n,c,i,where.get(n.lower()),g) for n,c,i,g in kind[1] if not want or n.lower() in want]
    for i,x in enumerate(apps):
        if x.cmd is None and (want or i<2): sys.exit(t["miss"].format(x.name))
    apps=[x for x in apps if x.cmd is not None]
    if not apps: sys.exit(t["miss"].format(o.apps))
    if running(BUSY,{x.ident for x in apps}-{None}): sys.exit(t["close"].format(", ".join("LibreOffice" if x.office else x.name for x in apps)))
    for x in apps:
        if x.name in EXPECTED and older(x.version,EXPECTED[x.name]): print(t["other"].format(x.name,x.version,EXPECTED[x.name]))
    print(", ".join(f"{x.name} {x.version}" for x in apps)); print(t["plan"].format(len(files),o.rounds,round(len(files)*o.rounds*len(apps)*(30 if o.work else 9)/60)+1),flush=True)
    cache=os.path.join(HOME,".cache"); os.makedirs(cache,exist_ok=True); base=tempfile.mkdtemp(prefix="memory-test-",dir=cache)
    res=[dict(name=t["own"].format(i+1) if own else os.path.basename(f),pages=pages(f),kib=round(os.path.getsize(f)/1024),runs={x.name:[] for x in apps}) for i,f in enumerate(files)]
    try:
        print(t["warm"],flush=True); prof={x:x.profile(base) for x in apps}
        for x in apps:
            try:
                P=x.start(shutil.copy(files[0],os.path.join(base,"first"+os.path.splitext(files[0])[1])),prof[x],base); g=lambda:processes(P.pid,x.ident); settle(g,8); stop(g)
            except Exception as e: print(f"  {x.name}: {e}")
        for r in range(o.rounds):
            for f,d in zip(files,res):
                for x in apps[r%len(apps):]+apps[:r%len(apps)]:
                    if x.name=="OnlyOffice" and f.endswith(".csv"): continue     # it asks how to open it and waits
                    try: m=measure(x,f,prof[x],base,keys,d["pages"])
                    except Exception as e: print(f"  {x.name}: {e}"); continue
                    d["runs"][x.name].append(m)
                    print(f"  {r+1}/{o.rounds}  {d['name']}  {x.name}: {m['open']['pss']+m['open']['card']:.0f} MiB",flush=True)
    finally: shutil.rmtree(base,ignore_errors=True)
    def med(d,x,ph):
        v=[m[ph]["pss"]+m[ph]["card"] for m in d["runs"][x.name] if ph in m and m[ph]["pss"]]; return statistics.median(v) if v else None
    allm=[m["open"] for d in res for x in apps for m in d["runs"][x.name]]; hidden=any(m["uses_card"] and not m["card_reported"] for m in allm)
    text=[];body=""
    for ph in [p for p in ("open","scroll","edit","typed","present") if any(p in m for d in res for v in d["runs"].values() for m in v)]:
        rows=[(d["name"],[med(d,x,ph) for x in apps]) for d in res]; w=max(len(r[0]) for r in rows+[(t["doc"],)]); top=max([v for _,r in rows for v in r if v] or [1])
        text+=["",t[ph],f"{t['doc']:<{w}}"+"".join(f"{x.name:>12}" for x in apps)]; body+=f"<h2>{t[ph]}</h2><table><tr><th>{t['doc']}"+"".join(f"<th>{x.name}" for x in apps)+"<th></tr>"
        for n,r in rows:
            text.append(f"{n:<{w}}"+"".join(f"{v:12.0f}" if v else f"{'—':>12}" for v in r))
            body+=f"<tr><td>{html.escape(n)}"+"".join(f"<td>{v:.0f}" if v else "<td>—" for v in r)+"<td>"+"".join(f'<i style="width:{240*(v or 0)/top:.0f}px;background:{c}"></i>' for v,c in zip(r,("#2ec27e","#99a","#e5a50a","#3584e4")))+"</tr>"
        body+="</table>"
    mc=machine(); who=", ".join(f"{x.name} {x.version} ({x.kind})" for x in apps); title=" / ".join(x.name for x in apps); info=" · ".join([mc["system"],mc["processor"],f"{mc['memory_gib']} GiB",*mc["graphics"]])
    text+=["",t["note"]]+([t["nocard"]] if hidden else [])+[who,info]; print("\n".join(text))
    p=os.path.join(o.output,"results"); json.dump(dict(format=2,machine=mc,versions={x.name:[x.version,x.kind] for x in apps},rounds=o.rounds,own_documents=own,documents=res),open(p+".json","w"),indent=1,ensure_ascii=False)
    open(p+".html","w").write(f'<!doctype html><html lang="{o.language}"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>{title}</title><style>body{{font:16px system-ui;max-width:50rem;margin:2rem auto;padding:0 1rem}}td,th{{text-align:left;padding:.3rem .8rem .3rem 0}}i{{display:block;height:.45rem;margin:2px;border-radius:3px}}</style><h1>{title}</h1>{body}<p>{html.escape(t["note"])} {html.escape(t["nocard"]) if hidden else ""}<p>{html.escape(who)}<br>{html.escape(info)}</html>')
    print(t["saved"],p+".html",p+".json")
if __name__=="__main__":
    try: main()
    except KeyboardInterrupt: sys.exit(1)
