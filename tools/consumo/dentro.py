# Lo lanza medir.py dentro del contenedor. Cada apertura, con perfil vacío. La memoria se mide con las funciones de memtest.py;
# la velocidad, mirando la pantalla virtual (Xvfb la guarda en un archivo) hasta que enseña lo definitivo.
import glob, json, mmap, os, shutil, subprocess, sys, tempfile, time
import numpy as np
sys.path.insert(0,"/w"); import memtest as m
P=json.load(open("/w/plan.json")); os.environ.update(DISPLAY=":7",LANG="C.UTF-8",XDG_CURRENT_DESKTOP="GNOME",XDG_SESSION_TYPE="x11",GDK_BACKEND="x11",XDG_RUNTIME_DIR="/tmp/r",NO_AT_BRIDGE="1",**P["entorno"])
for d in ("/tmp/r","/tmp/fb","/tmp/p"): os.makedirs(d,0o700,exist_ok=True)
AN,AL=1600,1000
subprocess.Popen(["Xvfb",":7","-screen","0",f"{AN}x{AL}x24","-fbdir","/tmp/fb"],stdout=-3,stderr=-3); time.sleep(2); subprocess.Popen(["openbox"],stdout=-3,stderr=-3); time.sleep(1)
f=open("/tmp/fb/Xvfb_screen0","rb"); mm=mmap.mmap(f.fileno(),0,prot=mmap.PROT_READ); PANT=np.frombuffer(mm,np.uint32,AN*AL,int.from_bytes(mm[:4],"big")+int.from_bytes(mm[76:80],"big")*12).reshape(AL,AN)
docs=sorted(glob.glob("/w/docs/*")); V=list(P["dirs"]); R={v:dict(memoria={os.path.basename(d):[] for d in docs},abrir_app=[],abrir_archivo=[],escribir=[]) for v in V}; teclas=m.Keys()
teclas.t.XTestFakeMotionEvent(teclas.d,-1,AN-1,AL-1,m.ctypes.c_ulong(0)); teclas.x.XFlush(teclas.d)     # el puntero, fuera de la ventana
def app(v):
    d=P["dirs"][v]; b=next(x for x in glob.glob(d+"/**/bin/"+P["app"],recursive=True)); os.environ["XDG_DATA_DIRS"]=os.path.dirname(os.path.dirname(b))+"/share:/usr/local/share:/usr/share"
    a=m.App(P["app"],P["app"],"-",b); h=a.profile("/tmp/p"); os.makedirs(h+"/.config/gtk-4.0",exist_ok=True); open(h+"/.config/gtk-4.0/settings.ini","w").write("[Settings]\ngtk-cursor-blink=0\n"); return a,h
def limpiar(): shutil.rmtree("/tmp/p",ignore_errors=True); os.makedirs("/tmp/p")
def foto(v,que): subprocess.run(["import","-display",":7","-window","root","-resize","50%",f"/w/{P['app']}-{v}-{que}.png"])
def memoria(v,doc):
    a,h=app(v); r=m.measure(a,doc,h,"/tmp/p",None,None); limpiar(); return r["open"]["pss"]
def quieta(get,t0,most=90):
    """Espera a que la pantalla y el procesador paren 2 s. Devuelve los segundos hasta que se vio lo definitivo (menos del 0,2 % de puntos distintos)."""
    F=[]; ult=PANT[::4,::2].copy(); cambio=time.perf_counter(); c=m.cpu(get()); tc=cambio
    while (t:=time.perf_counter())-t0<most:
        x=PANT[::4,::2].copy()
        if not np.array_equal(x,ult): F.append((t-t0,x)); ult=x; cambio=t
        if t-tc>=2:
            n=m.cpu(get()); parado=n-c<.15; c,tc=n,t
            if F and parado and t-cambio>=2: break
        time.sleep(.004)
    s=None
    for t,x in F[::-1]:
        if np.count_nonzero((x^ult)&0xffffff)>.002*ult.size: break
        s=t
    return s
ZONA=np.s_[110:,300:]     # sin la cabecera ni el panel lateral
def pulsar(k,i):
    """Milisegundos desde la tecla hasta que se ve lo escrito: bastantes puntos muy distintos en la página.
    GTK dibuja 60 veces por segundo, y el tiempo depende del momento de ese ciclo en que llega la tecla (en Petal, 22 o 32 ms).
    Por eso cada tecla, la número i, espera antes una parte distinta del ciclo. Son siempre las mismas, repartidas por igual, y no cuentan en el tiempo."""
    fin=time.perf_counter()+2; ult=PANT.copy(); q=time.perf_counter()
    while (t:=time.perf_counter())<fin and t-q<.12:     # que no quede nada por dibujar de la tecla anterior
        if not np.array_equal(PANT,ult): ult=PANT.copy(); q=t
        time.sleep(.005)
    time.sleep(i*.618034%1/60)
    verde=lambda x:(x[ZONA]>>8&255).astype(np.int16); a=PANT[ZONA].copy(); base=verde(PANT); t=time.perf_counter(); teclas.press(k,1,0)
    while time.perf_counter()-t<3:
        if not np.array_equal(PANT[ZONA],a):
            h=time.perf_counter(); a=PANT[ZONA].copy()
            if np.count_nonzero(np.abs((a>>8&255).astype(np.int16)-base)>60)>=(20 if P["app"]=="stem" else 150): return 1000*(h-t)
    return None
def velocidad(v,doc,veces=("abrir_app","abrir_archivo")*4,fotos=False):
    """Abre varias veces, porque estos tiempos varían más que la memoria; escribe solo en la última."""
    a,h=app(v); r=dict(abrir_app=[],abrir_archivo=[],escribir=[])
    for i,que in enumerate(veces):
        run=tempfile.mkdtemp(dir="/tmp/p"); shutil.copytree(h,run+"/home"); d=shutil.copy(doc,run+"/documento"+os.path.splitext(doc)[1])
        env=dict(os.environ,HOME=run+"/home"); t0=time.perf_counter(); p=subprocess.Popen(a.cmd+([d] if que=="abrir_archivo" else []),env=env,stdout=-3,stderr=-3,start_new_session=True); get=lambda:m.processes(p.pid,None)
        try:
            r[que].append(quieta(get,t0))
            if fotos: foto(v,que)
            if i==len(veces)-1:
                if P["app"]=="leaf": teclas.press("Next",10,.1); time.sleep(1)     # a un párrafo del capítulo 1
                if P["app"]=="petal": teclas.press("Tab",1,.5); teclas.press("F2",1,.5)
                L=[]
                for i in range(64):
                    x=pulsar("123456789"[i%9] if P["app"]=="stem" else "abcdefghij"[i%10],i)
                    if P["app"]=="stem": y=pulsar("Return",i+.5); x=x and y and x+y     # escribir un número y pasar a la celda siguiente
                    if i>=4: L.append(x)
                L=sorted(x for x in L if x); n=len(L)//4; r["escribir"].append(sum(L[n:len(L)-n])/len(L[n:len(L)-n]) if len(L)>40 else None)     # media de la mitad central
                if fotos: time.sleep(1); foto(v,"escribir"); print(v,[round(x) for x in L],flush=True)
        finally:
            m.stop(get)
            try: p.wait(5)
            except subprocess.TimeoutExpired: pass
    limpiar(); return r
grande=next(d for d in docs if os.path.basename(d)==P["grande"])
for v in V: velocidad(v,grande,("abrir_app","abrir_archivo"),True)     # calentamiento, con capturas para ver que el documento se ha abierto
for i in range(P["rondas"]):
    turno=V[i%len(V):]+V[:i%len(V)]
    for v in turno:
        for k,x in velocidad(v,grande).items(): R[v][k]+=x
    for d in docs if P["memoria"] else []:
        for v in turno: R[v]["memoria"][os.path.basename(d)].append(memoria(v,d))
    json.dump(R,open("/w/salida.json","w"))
