# Lo lanza vigilar.py dentro del contenedor. Usa las funciones de memtest.py: cada apertura, con perfil vacío.
import glob, json, os, shutil, subprocess, sys, time
sys.path.insert(0,"/w"); import memtest as m
P=json.load(open("/w/plan.json")); os.environ.update(DISPLAY=":7",LANG="C.UTF-8",XDG_CURRENT_DESKTOP="GNOME",XDG_SESSION_TYPE="x11",GDK_BACKEND="x11",XDG_RUNTIME_DIR="/tmp/r",NO_AT_BRIDGE="1"); os.makedirs("/tmp/r",0o700,exist_ok=True)
subprocess.Popen(["Xvfb",":7","-screen","0","1600x1000x24"],stdout=-3,stderr=-3); time.sleep(2); subprocess.Popen(["openbox"],stdout=-3,stderr=-3); time.sleep(1)
docs=sorted(glob.glob("/w/docs/*")); V=list(P["dirs"]); R={v:{os.path.basename(d):[] for d in docs} for v in V}
def abrir(v,doc,foto=None):
    d=P["dirs"][v]; bin=next(x for x in glob.glob(d+"/**/bin/"+P["app"],recursive=True)); os.environ["XDG_DATA_DIRS"]=os.path.dirname(os.path.dirname(bin))+"/share:/usr/local/share:/usr/share"
    para=m.stop
    if foto: m.stop=lambda g:(subprocess.run(["import","-display",":7","-window","root","-resize","50%",foto]),para(g))
    a=m.App(P["app"],P["app"],"-",bin); h=a.profile("/tmp/p"); r=m.measure(a,doc,h,"/tmp/p",None,None); m.stop=para; shutil.rmtree("/tmp/p",ignore_errors=True); os.makedirs("/tmp/p"); return r["open"]["pss"]
os.makedirs("/tmp/p",exist_ok=True)
for v in V: abrir(v,docs[-1],f"/w/{P['app']}-{v}.png")     # calentamiento, con captura para ver que el documento se ha abierto
for i in range(P["rondas"]):
    for d in docs:
        for v in V[i%len(V):]+V[:i%len(V)]: R[v][os.path.basename(d)].append(abrir(v,d))
json.dump(R,open("/w/salida.json","w"))
