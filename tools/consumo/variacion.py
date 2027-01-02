#!/usr/bin/env python3
"""Calcula los límites de limites.json a partir de tandas de una misma versión (los salida.json que deja medir.py en TRABAJO/w).
  python3 variacion.py stem 0.1.0-alpha.9,0.1.0-beta.1 tanda1.json tanda2.json     las versiones que se usan de cada tanda
Simula miles de veces medir dos veces la misma versión con 5 rondas, y da la diferencia que el azar supera 1 de cada 100 veces."""
import json, math, random, sys
from medir import AQUI, VEL, cambio, centro, resumen
N,RONDAS=4000,5; azar=random.Random(1)
def main():
    app,ver,*F=sys.argv[1:]; T=[t for f in F for v,t in json.load(open(f)).items() if v in ver.split(",")]; C={}
    solo=not any(any(t["memoria"].values()) for t in T)     # tandas que solo miden la velocidad: los límites de memoria se quedan como están
    if solo:
        for t in T: t["memoria"]={"-":[1]*len(t["escribir"])}
    def una(t):     # rondas enteras, las mismas para todo: lo que se mide seguido sube y baja a la vez
        n=len(t["escribir"]); quien=azar.choices(range(n),k=RONDAS); k=math.sqrt(n/(n-1))
        def sorteo(v): c=centro(v); g=len(v)//n; return [c+k*(x-c) for i in quien for x in v[i*g:i*g+g] if x is not None]
        return dict(memoria={d:sorteo(v) for d,v in t["memoria"].items() if v},**{k_:sorteo(t[k_]) for k_,_,_ in VEL})
    for i in range(N):
        t=T[i%len(T)]; a,b=una(t),una(t); A,B=resumen(a),resumen(b)
        for k in A: C.setdefault(k,[]).append(cambio(A[k],B[k]))
        for d in a["memoria"]: C.setdefault(("doc",d),[]).append(cambio(centro(a["memoria"][d]),centro(b["memoria"][d])))
    lim={k:round(max(1 if k=="memoria" else 2 if isinstance(k,tuple) else 5,sorted(v)[int(.99*N)]),1) for k,v in C.items()}
    L=json.load(open(AQUI+"/limites.json")); nuevo={**{k:v for k,v in lim.items() if isinstance(k,str)},"documentos":{k[1]:v for k,v in lim.items() if not isinstance(k,str)}}
    if solo: del nuevo["memoria"],nuevo["documentos"]
    L.setdefault(app,{}).setdefault("variacion",{}).update(nuevo)
    json.dump(L,open(AQUI+"/limites.json","w"),indent=1,ensure_ascii=False); print(json.dumps(L[app],indent=1))
main()
