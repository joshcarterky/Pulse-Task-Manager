import csv
from statistics import mean

with open("work/v04-measurements.csv",encoding="utf-8-sig") as f:
    data=list(csv.DictReader(f))
results={}
for name in ("Overview","Meter","Previous","Windows"):
    rows=[r for r in data if r["App"]==name]
    assert len(rows)>1 and len({r["PID"] for r in rows})==1
    a,b=rows[0],rows[-1]
    elapsed=float(b["Time"])-float(a["Time"])
    cpu=100*(float(b["CPU"])-float(a["CPU"]))/elapsed/int(a["LogicalProcessors"])
    results[name]=[cpu,mean(float(r["MiB"]) for r in rows),mean(float(r["Private"]) for r in rows)]
results["Pulse 0.4 combined"]=[a+b for a,b in zip(results["Overview"],results["Meter"])]
with open("work/v04-summary.csv","w",newline="") as f:
    w=csv.writer(f)
    w.writerow(["Program","CPU percent","Working set MiB","Private committed MiB"])
    for name,vals in results.items():
        row=[name,*[round(v,5) for v in vals]]
        w.writerow(row)
        print(*row)
