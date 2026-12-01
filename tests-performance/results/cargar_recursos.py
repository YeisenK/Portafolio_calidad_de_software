#!/usr/bin/env python3
"""Carga los CSV de CPU/RSS del SUT en InfluxDB (medida sut_resources) para
verlos en Grafana junto a la latencia y el throughput de k6."""
import glob, os, urllib.request
for f in sorted(glob.glob(os.path.join(os.path.dirname(__file__), "*_cpu.csv"))):
    tag = os.path.basename(f)[:-8]
    lines = []
    for row in open(f).read().split("\n")[1:]:
        if not row: continue
        t, cpu, rss = row.split(",")
        lines.append(f"sut_resources,testid={tag} cpu={cpu},rss_mb={rss} {int(t)*10**9}")
    urllib.request.urlopen(urllib.request.Request("http://localhost:8086/write?db=k6", "\n".join(lines).encode()))
    print(tag, len(lines), "muestras")
