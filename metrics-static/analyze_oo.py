#!/usr/bin/env python3
"""CBO (acoplamiento) y LCOM (cohesión) para src/matching/*.rs.

Adaptación a Rust (no hay clases): struct+impl = "clase"; módulo = unidad
de acoplamiento. CBO = nº de tipos/módulos *propios del proyecto o de crates
externos* distintos de los que depende la unidad (primitivos y std::Vec/Option
no cuentan). LCOM-HS (Henderson-Sellers) = (mean(μ(f)) − m) / (1 − m),
con m = nº de métodos y μ(f) = nº de métodos que usan el campo f.
"""
import re, sys, json, pathlib
SRC = pathlib.Path(__file__).resolve().parents[2]
EXT = {"DateTime","Utc","Serialize","Deserialize","Instant","OnceLock","RwLock","HashMap","HashSet","BufWriter","Path","Ordering"}
def uses(text):
    names=set()
    for m in re.finditer(r"^use\s+([^;]+);", text, re.M|re.S):
        body=m.group(1)
        for t in re.findall(r"\b([A-Z][A-Za-z0-9_]*)\b", body): names.add(t)
    return names
def modules(text):
    mods=set()
    for m in re.finditer(r"\b(dimensions::\w+|candidates|matrix|interaction_repository|student_repository|path_utils|vector|config|elo::\w+|crate::observability::\w+|normalize_weighted_score)::", text):
        mods.add(m.group(1))
    return mods
report={}
for f in sorted(SRC.glob("*.rs")):
    if f.name=="mod.rs": continue
    t=f.read_text()
    types={n for n in uses(t) if n in re.findall(r"\b"+n+r"\b", t.split("\n",0)[0]) or True}
    body=re.sub(r"^use [^;]+;","",t,flags=re.M|re.S)
    used_types={n for n in types if len(re.findall(r"\b"+n+r"\b",body))>0}
    report[f.name]={"tipos":sorted(used_types),"modulos":sorted(modules(body)),
                    "CBO_tipos":len(used_types),"CBO_modulos":len(modules(body))}
    report[f.name]["CBO_total"]=report[f.name]["CBO_tipos"]+report[f.name]["CBO_modulos"]
# LCOM-HS para UserMatrix
t=(SRC/"matrix.rs").read_text()
fields=["users","by_id","by_modality","by_modality_active"]
impl=re.search(r"impl UserMatrix \{(.*?)\n\}\n\n/// On-disk", t, re.S).group(1)
methods=re.split(r"\n    (?=(?:pub )?fn )", impl)
meths={}
for mth in methods:
    n=re.match(r"(?:pub )?fn (\w+)", mth)
    if n: meths[n.group(1)]=mth
usage={f:0 for f in fields}
detail={}
for name,body in meths.items():
    used=[f for f in fields if re.search(r"(self\.|matrix\.|m\.)"+f+r"\b", body)]
    detail[name]=used
    for f in used: usage[f]+=1
m=len(meths); a=len(fields)
mean=sum(usage.values())/a
lcom_hs=(mean-m)/(1-m)
# LCOM1 (Chidamber-Kemerer): pares de métodos sin campos compartidos − con campos compartidos
P=Q=0
names=list(meths)
for i in range(m):
    for j in range(i+1,m):
        if set(detail[names[i]]) & set(detail[names[j]]): Q+=1
        else: P+=1
out={"CBO":report,"UserMatrix":{"metodos":m,"campos":a,"uso_por_campo":usage,"LCOM_HS":round(lcom_hs,3),
     "LCOM1":max(P-Q,0),"P":P,"Q":Q,"metodos_que_no_usan_ningun_campo":[k for k,v in detail.items() if not v],
     "detalle":detail}}
pathlib.Path(__file__).with_name("oo_metrics.json").write_text(json.dumps(out,indent=2,ensure_ascii=False))
print(json.dumps(out,indent=2,ensure_ascii=False))
