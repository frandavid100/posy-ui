#!/usr/bin/env python3
"""Mide la memoria que ocupan Leaf, Stem y Petal al abrir documentos, sin tarjeta gráfica. Ver LEEME.md.
  python3 medir.py leaf --archivo X.tar.xz        compara un paquete (o carpeta) sin publicar con la última versión publicada
  python3 medir.py leaf --entre beta.1 beta.2     compara dos versiones publicadas
  python3 medir.py --historico H.json             mide las apps con versión nueva y las apunta en H.json
Las versiones que se comparan se miden en la misma ejecución y por turnos, para que una actualización del
sistema de prueba no se confunda con un cambio de la app. Salida: 0 bien, 3 alguna sube más del tope, 1 error."""
import argparse, datetime, glob, hashlib, json, os, re, shutil, statistics as S, subprocess, sys, time
AQUI=os.path.dirname(os.path.abspath(__file__)); TOPE=5; GH="https://github.com/frandavid100/"
# Los documentos de prueba (52 MB) no están en main: se bajan de un commit de la PR 4.
PAQUETE=("documentos-consumo-2","https://raw.githubusercontent.com/frandavid100/posy-ui/1f702ad8613765a504b98166dabb7f0e8c85d703/tools/consumo/documentos-consumo-2.zip","6cfaca7d4b771295ce4e14a756113ad9c84f1dc9d59e6e82f6337b5c70ac3d77")
APPS=("leaf","stem","petal")
IMG="posy-vigilar"
DOCKER='''FROM ubuntu:26.10
ENV DEBIAN_FRONTEND=noninteractive
RUN sed -i 's|https://|http://|g' /etc/apt/sources.list.d/*.sources; apt-get update && apt-get install -y --no-install-recommends xvfb openbox dbus-x11 python3 libgtk-4-1 libadwaita-1-0 librsvg2-common shared-mime-info adwaita-icon-theme gsettings-desktop-schemas at-spi2-core fonts-dejavu-core fonts-liberation fonts-crosextra-carlito fonts-crosextra-caladea fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji libgl1-mesa-dri libegl1 mesa-vulkan-drivers hunspell-es hunspell-en-us imagemagick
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
    """dirs: {versión: carpeta}. Devuelve {versión: {documento: [MiB,…]}}"""
    w=f"{T}/w"; shutil.rmtree(w,ignore_errors=True); os.makedirs(w+"/docs")
    for d in docs: shutil.copy(d,w+"/docs/")
    shutil.copy(AQUI+"/memtest.py",w); shutil.copy(AQUI+"/dentro.py",w)
    json.dump(dict(app=app,dirs={v:"/apps/"+os.path.basename(d) for v,d in dirs.items()},rondas=rondas),open(w+"/plan.json","w"))
    subprocess.run(["docker","run","--rm","--init","--network","none","--shm-size=1g","-v",f"{T}/apps:/apps:ro","-v",f"{w}:/w",IMG,"dbus-run-session","--","python3","-B","/w/dentro.py"],check=True,stdout=-3,stderr=-3)
    os.makedirs(T+"/capturas",exist_ok=True)
    for f in glob.glob(w+"/*.png"): shutil.copy(f,T+"/capturas/")
    print(f"  capturas en {T}/capturas"); return json.load(open(w+"/salida.json"))
def media(r): return S.mean(S.median(v) for v in r.values())
def tam(d): return round(sum(os.path.getsize(os.path.join(p,f)) for p,_,fs in os.walk(d) for f in fs if not os.path.islink(os.path.join(p,f)))/2**20,1)
def main():
    a=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter); a.add_argument("apps",nargs="*"); a.add_argument("--entre",nargs=2); a.add_argument("--archivo")
    a.add_argument("--historico"); a.add_argument("--rondas",type=int,default=3); a.add_argument("--trabajo",default="/tmp/vigilar"); o=a.parse_args(); T=o.trabajo; os.makedirs(T+"/apps",exist_ok=True)
    HIST=o.historico; H=json.load(open(HIST)) if HIST and os.path.exists(HIST) else []; mal=False
    if set(o.apps)-set(APPS) or ((o.entre or o.archivo) and len(o.apps)!=1) or not (o.entre or o.archivo or HIST): a.error("di qué medir: una app con --archivo o --entre, o --historico")
    if o.archivo and not os.path.exists(o.archivo): a.error(f"no existe {o.archivo}")
    for app in o.apps or APPS:
        vs=versiones(app); fijas=[h for h in H if h["app"]==app]; ult=fijas[-1]["version"] if fijas else None; ref=fijas[0]["version"] if fijas else None
        ver=lambda s:next(v for v in vs if v==s or v.endswith("-"+s))
        ultima=lambda:next(v for v in reversed(vs) if hay(app,v))
        if o.entre: orden=[ver(x) for x in o.entre]
        elif o.archivo: orden=[ultima(),"sin-publicar"]
        else:
            nueva=ultima()
            if nueva==ult: print(f"{app}: sin versión nueva desde {ult}"); continue
            orden=list(dict.fromkeys(x for x in (ref,ult,nueva) if x)); print(f"{app}: publicadas desde la última medida: {', '.join(vs[vs.index(ult)+1:] if ult else [nueva])}")
        docs=sorted(glob.glob(f"{documentos(T)}/{app}/*.*"))
        dirs={v:desplegar(app,v,o.archivo if v=="sin-publicar" else None,T) for v in orden}; docker(); print(f"{app}: {', '.join(orden)}; {len(docs)} documentos, {o.rondas} rondas",flush=True)
        r=medir(app,dirs,docs,o.rondas,T); m={v:media(r[v]) for v in orden}; n,p=orden[-1],orden[-2] if len(orden)>1 else None
        for d in r[n]: print("  %-28s"%d+"".join("%9.1f"%S.median(r[v][d]) for v in orden))
        print("  %-28s"%"media"+"".join("%9.1f"%m[v] for v in orden))
        sube=100*(m[n]/m[p]-1) if p else None
        if p: print(f"  {app} {n}: {sube:+.1f} % respecto a {p}"+(f"; {100*(m[n]/m[orden[0]]-1):+.1f} % respecto a la referencia, {orden[0]}" if len(orden)>2 else "")+("   *** SUPERA EL TOPE ***" if sube>TOPE else ""))
        mal|=bool(p and sube>TOPE)
        if not (o.entre or o.archivo):
            H.append(dict(app=app,version=n,fecha=datetime.date.today().isoformat(),media_mib=round(m[n],1),anterior=p,anterior_mib=round(m[p],1) if p else None,cambio_pct=round(sube,1) if p else None,disco_mib=tam(dirs[n]),rondas=o.rondas,documentos={d:round(S.median(x),1) for d,x in r[n].items()}))
            json.dump(H,open(HIST,"w"),indent=1,ensure_ascii=False)
    sys.exit(3 if mal else 0)
main()
