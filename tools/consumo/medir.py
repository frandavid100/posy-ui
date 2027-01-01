#!/usr/bin/env python3
"""Mide la memoria y la velocidad de Leaf, Stem y Petal, sin tarjeta gráfica. Ver LEEME.md.
  python3 medir.py leaf --archivo X.tar.xz            compara un paquete (o carpeta) sin publicar con la mejor versión publicada
  python3 medir.py leaf --archivo X.tar.xz --grande   lo mismo para una 0.2, 0.3…: exige que mejore a la versión grande anterior
  python3 medir.py leaf --entre beta.1 beta.2         compara dos versiones publicadas
  python3 medir.py --historico H.json                 mide las apps con versión nueva y las apunta en H.json
Las versiones que se comparan se miden en la misma ejecución y por turnos, para que un cambio del sistema de prueba
no se confunda con uno de la app. Salida: 0 bien, 3 empeora (o no mejora, con --grande), 1 error."""
import argparse, datetime, glob, hashlib, json, os, re, shutil, statistics as S, subprocess, sys, time
AQUI=os.path.dirname(os.path.abspath(__file__)); GH="https://github.com/frandavid100/"
# Los documentos de prueba (52 MB) no están en main: se bajan de un commit de la PR 4.
PAQUETE=("documentos-consumo-2","https://raw.githubusercontent.com/frandavid100/posy-ui/1f702ad8613765a504b98166dabb7f0e8c85d703/tools/consumo/documentos-consumo-2.zip","6cfaca7d4b771295ce4e14a756113ad9c84f1dc9d59e6e82f6337b5c70ac3d77")
APPS=("leaf","stem","petal")
GRANDE=dict(leaf="04-novel.docx",stem="04-many-rows.xlsx",petal="03-text-100-slides.pptx")     # para medir la velocidad; no cambiarlos
VEL=(("abrir_app","abrir la app","s"),("abrir_archivo","abrir un archivo grande","s"),("escribir","escribir en él","ms"))
LIMITES=json.load(open(AQUI+"/limites.json"))     # por app: la mejor versión y cuánto varía cada medida sin cambiar nada
IMG="posy-vigilar-2"
DOCKER='''FROM ubuntu:26.10
ENV DEBIAN_FRONTEND=noninteractive
RUN sed -i 's|https://|http://|g' /etc/apt/sources.list.d/*.sources; apt-get update && apt-get install -y --no-install-recommends xvfb openbox dbus-x11 python3 python3-numpy libxtst6 libgtk-4-1 libadwaita-1-0 librsvg2-common shared-mime-info adwaita-icon-theme gsettings-desktop-schemas at-spi2-core fonts-dejavu-core fonts-liberation fonts-crosextra-carlito fonts-crosextra-caladea fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji libgl1-mesa-dri libegl1 mesa-vulkan-drivers hunspell-es hunspell-en-us imagemagick
'''
def sh(*c,**k): return subprocess.run(c,check=True,text=True,capture_output=True,**k).stdout
def bajar(url,a):
    subprocess.run(["curl","-sSfL","--retry","3","-o",a+".parte",url],check=True); os.replace(a+".parte",a); return a
def suma(a): return hashlib.sha256(open(a,"rb").read()).hexdigest()
def documentos(T):
    n,url,sha=PAQUETE; d=f"{T}/{n}"
    if not os.path.isdir(d):
        a=bajar(url,f"{T}/{n}.zip")
        if suma(a)!=sha: sys.exit(f"{a}: no coincide la suma")
        shutil.unpack_archive(a,d+".parte"); os.rename(d+".parte",d)
    return d
def paquete(app,v): return f"{app.capitalize()}-{v}-flatpark-x86_64.tar.xz"
def hay(app,v): return not subprocess.run(["curl","-sfI","--retry","3","-o","/dev/null",f"{GH}{app}/releases/download/v{v}/{paquete(app,v)}"]).returncode
def versiones(app):
    r=[m for l in sh("git","ls-remote","--tags",GH+app).splitlines() if (m:=re.search(r"refs/tags/v((\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.(\d+))?)$",l))]
    return [m[1] for m in sorted(r,key=lambda m:(int(m[2]),int(m[3]),int(m[4]),m[5] or "z",int(m[6] or 0)))]
def desplegar(app,ver,archivo,T):
    d=f"{T}/apps/{app}-{ver}"
    if archivo: shutil.rmtree(d,ignore_errors=True)
    elif os.path.isdir(d): return d
    if archivo and os.path.isdir(archivo): shutil.copytree(archivo,d,symlinks=True); return d
    tar=archivo or bajar(f"{GH}{app}/releases/download/v{ver}/{paquete(app,ver)}",f"{T}/{paquete(app,ver)}")
    if not archivo:
        s=re.search(r"^(\w{64}) [ *]?(?:\./)?"+re.escape(paquete(app,ver))+"$",sh("curl","-sSfL","--retry","3",f"{GH}{app}/releases/download/v{ver}/SHA256SUMS"),re.M)
        if s and s[1]!=suma(tar): sys.exit(f"{tar}: no coincide la suma")
    os.makedirs(d+".parte",exist_ok=True); subprocess.run(["tar","-xf",tar,"-C",d+".parte","--no-same-owner"],check=True); os.rename(d+".parte",d); return d
def docker():
    if subprocess.run(["docker","info"],capture_output=True).returncode:
        if os.path.exists("/var/run/docker.pid"): os.remove("/var/run/docker.pid")
        subprocess.Popen(["dockerd"],stdout=open("/tmp/dockerd.log","w"),stderr=-2,start_new_session=True)
        for _ in range(40):
            time.sleep(1)
            if not subprocess.run(["docker","info"],capture_output=True).returncode: break
    if not sh("docker","images","-q",IMG).strip(): subprocess.run(["docker","build","--network","host","-t",IMG,"-"],input=DOCKER,text=True,check=True,stdout=-3)
def medir(app,dirs,docs,rondas,T):
    """dirs: {versión: carpeta}. Devuelve {versión: {"memoria": {documento: [MiB,…]}, "abrir_app": [s,…], "abrir_archivo": [s,…], "escribir": [ms,…]}}"""
    w=f"{T}/w"; shutil.rmtree(w,ignore_errors=True); os.makedirs(w+"/docs")
    for d in docs: shutil.copy(d,w+"/docs/")
    shutil.copy(AQUI+"/memtest.py",w); shutil.copy(AQUI+"/dentro.py",w)
    json.dump(dict(app=app,dirs={v:"/apps/"+os.path.basename(d) for v,d in dirs.items()},rondas=rondas,grande=GRANDE[app],memoria=True,entorno={}),open(w+"/plan.json","w"))
    subprocess.run(["docker","run","--rm","--init","--network","none","--shm-size=1g","-v",f"{T}/apps:/apps:ro","-v",f"{w}:/w",IMG,"dbus-run-session","--","python3","-B","/w/dentro.py"],check=True,stdout=-3,stderr=-3)
    os.makedirs(T+"/capturas",exist_ok=True)
    for f in glob.glob(T+"/capturas/*.png"): os.remove(f)
    for f in glob.glob(w+"/*.png"): shutil.copy(f,T+"/capturas/")
    print(f"  capturas en {T}/capturas"); return json.load(open(w+"/salida.json"))
def centro(v,recorte=0):
    """Media; en los tiempos, sin el cuarto más bajo ni el más alto, por los tirones del sistema. Algunos documentos ocupan
    unas veces más y otras menos: ahí la media varía menos que la mediana, que cae en un lado o en otro."""
    v=sorted(x for x in v if x is not None); n=int(len(v)*recorte)
    if not v: sys.exit("Una medida no ha dado ningún resultado: mira las capturas")
    return S.mean(v[n:len(v)-n])
def resumen(r):
    """Media de la memoria; cada tiempo; y la velocidad en conjunto: la media geométrica de los tres tiempos."""
    m=dict(memoria=S.mean(centro(v) for v in r["memoria"].values()),**{k:centro(r[k],.25) for k,_,_ in VEL}); m["velocidad"]=S.geometric_mean(m[k] for k,_,_ in VEL); return m
def cambio(a,b): return 100*(b/a-1)
def juzgar(c,lim): return "EMPEORA" if c>lim else "mejora" if c<-lim else "igual: dentro de la variación"
def comparar(app,r,viejas,n,grande=None,rondas=5):
    """viejas: {"memoria": versión, "velocidad": versión}. Escribe el resultado y devuelve los motivos para no publicar."""
    f=(5/max(5,rondas))**.5; L={k:round(v*f,1) if k!="documentos" else {d:round(x*f,1) for d,x in v.items()} for k,v in LIMITES[app]["variacion"].items()}     # con más rondas, el azar pesa menos
    M={v:resumen(x) for v,x in r.items()}; no=[]; p=viejas["memoria"]; A,B=r[p]["memoria"],r[n]["memoria"]
    fila=lambda t,a,b,lim,u="",d=1: print(f"  {t:<28}{a:>9.{d}f}{b:>9.{d}f} {u:<4}{cambio(a,b):+6.1f} %  (límite {lim} %)  {juzgar(cambio(a,b),lim)}")
    print(f"\nMemoria en MiB: {p} y {n}")
    for d in B: fila(d,centro(A[d]),centro(B[d]),L["documentos"][d])
    fila("MEDIA",M[p]["memoria"],M[n]["memoria"],L["memoria"])
    if cambio(M[p]["memoria"],M[n]["memoria"])>L["memoria"]: no.append(f"gasta más memoria que {p}")
    q=viejas["velocidad"]; print(f"\nVelocidad: {q} y {n}")
    for k,t,u in VEL:
        fila(t,M[q][k],M[n][k],L[k],u,2 if u=="s" else 1)
        if cambio(M[q][k],M[n][k])>L[k]: no.append(f"tarda más que {q} en {t}")
    fila("EN CONJUNTO (índice)",100,100*M[n]["velocidad"]/M[q]["velocidad"],L["velocidad"])
    if grande:
        print(f"\nFrente a la versión grande anterior, {grande}:")
        for k,t in (("memoria","memoria"),("velocidad","velocidad")):
            c=cambio(M[grande][k],M[n][k]); print(f"  {t}: {c:+.1f} % (límite {L[k]} %), "+("mejora de verdad" if c<-L[k] else "NO se puede decir que mejore: cae dentro de la variación" if c<=L[k] else "EMPEORA"))
            if c>=-L[k]: no.append(f"no mejora de verdad la {t} de {grande}")
    print(f"\n{app} {n}: "+("NO PUBLICAR TODAVÍA: "+"; ".join(no) if no else "bien")); return no,M
def tam(d): return round(sum(os.path.getsize(os.path.join(p,f)) for p,_,fs in os.walk(d) for f in fs if not os.path.islink(os.path.join(p,f)))/2**20,1)
def main():
    a=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter); a.add_argument("apps",nargs="*"); a.add_argument("--entre",nargs=2); a.add_argument("--archivo")
    a.add_argument("--historico"); a.add_argument("--grande",action="store_true"); a.add_argument("--rondas",type=int,default=5); a.add_argument("--trabajo",default="/tmp/vigilar"); o=a.parse_args(); T=os.path.abspath(o.trabajo); os.makedirs(T+"/apps",exist_ok=True)
    HIST=o.historico; H=json.load(open(HIST)) if HIST and os.path.exists(HIST) else []; mal=False
    if set(o.apps)-set(APPS) or ((o.entre or o.archivo) and len(o.apps)!=1) or not (o.entre or o.archivo or HIST): a.error("di qué medir: una app con --archivo o --entre, o --historico")
    if o.archivo and not os.path.exists(o.archivo): a.error(f"no existe {o.archivo}")
    if o.rondas<5: print("Aviso: los límites valen para 5 rondas o más; con menos, la medida varía más.")
    for app in o.apps or APPS:
        vs=versiones(app); fijas=[h for h in H if h["app"]==app]; ult=fijas[-1]["version"] if fijas else None; mejor=LIMITES[app]["mejor"]
        ver=lambda s:next((v for v in vs if v==s or v.endswith("-"+s)),None) or sys.exit(f"{app}: no hay versión {s}")
        if o.entre: p,n=map(ver,o.entre); viejas=dict(memoria=p,velocidad=p)
        elif o.archivo: n="sin-publicar"; viejas=mejor
        else:
            n=next(v for v in reversed(vs) if hay(app,v)); viejas=mejor
            if n==ult: print(f"{app}: sin versión nueva desde {ult}"); continue
            print(f"{app}: publicadas desde la última medida: {', '.join(vs[vs.index(ult)+1:] if ult else [n])}")
        serie=lambda v:v.split(".")[:2]; grande=None
        if o.grande:
            grande=next((v for v in reversed(vs) if "-" not in v and (n not in vs or vs.index(v)<vs.index(n) and serie(v)!=serie(n))),None)
            if not grande: sys.exit(f"{app}: aún no hay una versión grande anterior con la que comparar; quita --grande")
        orden=list(dict.fromkeys(x for x in (viejas["memoria"],viejas["velocidad"],grande,n) if x))
        docs=sorted(glob.glob(f"{documentos(T)}/{app}/*.*"))
        dirs={v:desplegar(app,v,o.archivo if v=="sin-publicar" else None,T) for v in orden}; docker(); print(f"{app}: {', '.join(orden)}; {len(docs)} documentos, {o.rondas} rondas, unos {round(len(orden)*(o.rondas*(len(docs)*8+75)+20)/60)} minutos",flush=True)
        r=medir(app,dirs,docs,o.rondas,T); no,M=comparar(app,r,viejas,n,grande,o.rondas); mal|=bool(no)
        if not (o.entre or o.archivo):
            for k in ("memoria","velocidad"):
                if n!=mejor[k] and cambio(M[mejor[k]][k],M[n][k])<-LIMITES[app]["variacion"][k]: print(f"  Es la mejor hasta la fecha en {k}: ponla en limites.json")
            H.append(dict(app=app,version=n,fecha=datetime.date.today().isoformat(),media_mib=round(M[n]["memoria"],1),**{k:round(M[n][k],3) for k,_,_ in VEL},comparada_con=viejas,cambio_memoria_pct=round(cambio(M[viejas["memoria"]]["memoria"],M[n]["memoria"]),1),cambio_velocidad_pct=round(cambio(M[viejas["velocidad"]]["velocidad"],M[n]["velocidad"]),1),problemas=no,disco_mib=tam(dirs[n]),rondas=o.rondas,documentos={d:round(centro(x),1) for d,x in r[n]["memoria"].items()}))
            json.dump(H,open(HIST,"w"),indent=1,ensure_ascii=False)
    sys.exit(3 if mal else 0)
if __name__=="__main__": main()
