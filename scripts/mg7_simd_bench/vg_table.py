import glob, json, os, sys
root = os.environ["MG7_BENCH_ROOT"] + "/vg"
rows = {}
for cfg in ("base", "v3", "v4"):
    for f in glob.glob(f"{root}/criterion-{cfg}/eval_m2/*/*/new/estimates.json"):
        parts = f.split("/")
        bench, proc = parts[-4], parts[-3]
        if bench not in ("forward", "lanes4", "lanes8"):
            continue
        med = json.load(open(f))["median"]["point_estimate"] / 16.0
        rows.setdefault(proc, {})[f"{cfg}_{bench}"] = med
json.dump(rows, open(f"{root}/vg_ns_per_me.json", "w"), indent=1, sort_keys=True)
cols = [f"{c}_{b}" for c in ("base", "v3", "v4") for b in ("forward", "lanes4", "lanes8")]
print(f"{'process':24s}" + "".join(f"{c:>14s}" for c in cols))
for p, r in sorted(rows.items()):
    print(f"{p:24s}" + "".join(f"{r.get(c, float('nan')):14.1f}" for c in cols))
