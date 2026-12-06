"""Annotate a per-point census with each function's definition site.

Reads the `file<TAB>function<TAB>rows` lines `per_point_census.sh` writes and
prints, for each, the line its `fn` is defined on at the current checkout, how
its signature reads the scalar field, and whether its body branches on a
value. Columns:

    file:line  function  scalar  branches  rows

`scalar` is `generic` where the function or its impl block is generic in
`F: Real` (or another `Real` parameter), `f64` where its signature or body
names `f64` and it is not generic, and `none` otherwise. `branches` counts the
body's comparison operators and `if`/`match`/`while` keywords, a screen for the
classification and not the classification itself: a branch on a card
constant counts the same as one on a sampled value.

With `--audit <audit.tsv>`, the census is checked against the audit's
verdicts instead (`research/kb/performance/per-point-chain-audit.tsv`): every
census function must carry a verdict, every verdict must name a census
function or be marked as listed by reading (`rows` = `read`), and every
verdict marked ported (`ported` in its owner column) must read `generic` at
the current checkout, or, as `ported via <function>`, name a listed function
that does. The audit table is printed with the sites
and scalar columns regenerated; `--write` writes it back.

Usage: python3 scripts/census_signatures.py <census.tsv>
       python3 scripts/census_signatures.py --audit <audit.tsv> [--write] <census.tsv>
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?fn\s+(\w+)")
IMPL = re.compile(r"^impl\b(.*?)\{?\s*$")
COMPARE = re.compile(r"(?<![<>=!-])(?:<=|>=|==|!=|(?<!\w)<(?![\w<(:\[&'])|(?<![-=])>(?![>=]))")
KEYWORD = re.compile(r"\b(?:if|match|while)\b")


def definitions(path):
    """Every `fn` in `path`: name, line, the enclosing impl header, and its body."""
    lines = path.read_text().splitlines()
    out = []
    impl, impl_depth, depth = None, None, 0
    i = 0
    while i < len(lines):
        line = lines[i]
        stripped = line.split("//")[0]
        m_impl = IMPL.match(stripped)
        if m_impl and depth == 0:
            impl, impl_depth = stripped, depth
        m = FN.match(stripped)
        if m:
            start = i
            sig = []
            body_depth = None
            j = i
            body = []
            while j < len(lines):
                text = lines[j].split("//")[0]
                if body_depth is None:
                    sig.append(text)
                    if "{" in text:
                        body_depth = 0
                        text = text[text.index("{"):]
                    elif text.rstrip().endswith(";"):
                        break
                    else:
                        j += 1
                        continue
                body.append(text)
                body_depth += text.count("{") - text.count("}")
                if body_depth <= 0:
                    break
                j += 1
            out.append((m.group(1), start + 1, impl, " ".join(sig), "\n".join(body)))
        depth += stripped.count("{") - stripped.count("}")
        if depth == 0 and impl is not None and impl_depth == 0 and "}" in stripped:
            impl = None
        i += 1
    return out


def scalar(impl, sig, body):
    generic = re.compile(r"\b\w+\s*:\s*(?:[\w:]+\s*\+\s*)*Real\b|LaneField|<F>|\bfn\s+\w+<[^>]*\bF\b")
    if generic.search(sig) or (impl and generic.search(impl)):
        return "generic"
    if "f64" in sig or "f64" in body or re.search(r"\bV\b|PhaseSpacePoint|FlavorRow", sig):
        return "f64"
    return "none"


def branches(body):
    code = re.sub(r"\"(?:\\.|[^\"\\])*\"", "", body)
    code = re.sub(r"\w+::<[^>]*>|<[\w:, &']*>", "", code)
    return len(COMPARE.findall(code)) + len(KEYWORD.findall(code))


def key(func):
    """The audit's name for a census function: crate prefix and same-name note
    dropped, `Type as Trait::method` read as `Type::method`, and the `'2`
    callgrind gives a recursive cycle's second entry removed."""
    f = func.split(" (+")[0].removeprefix("vibegraph::")
    if " as " in f:
        ty, rest = f.split(" as ", 1)
        f = ty + "::" + rest.rsplit("::", 1)[-1]
    return f.removesuffix("'2")


AUDIT_COLUMNS = ["site", "function", "scalar", "class", "form", "owner", "rows", "note"]


def audit(annotated, path, write):
    lines = Path(path).read_text().splitlines()
    head = [l for l in lines if l.startswith("#")]
    rows = [dict(zip(AUDIT_COLUMNS, l.split("\t"))) for l in lines if l and not l.startswith("#")]
    rows = [r for r in rows if r["function"] != "function"]
    verdicts = {r["function"]: r for r in rows}
    errors = []
    seen = set()
    out = []
    for site, func, sc, _, census_rows in annotated:
        k = key(func)
        if k in seen:
            continue
        seen.add(k)
        r = verdicts.get(k)
        if r is None:
            errors.append(f"unclassified: {k} ({site})")
            continue
        out.append({**r, "site": site, "scalar": sc, "rows": census_rows})
    for k, r in verdicts.items():
        if k in seen:
            continue
        if r["rows"] != "read":
            errors.append(f"not in the census and not marked read: {k}")
        site, _, sc, _, _ = locate(r["site"].split(":")[0], k, "read")
        out.append({**r, "site": site, "scalar": sc})
    by_name = {r["function"]: r for r in out}
    for r in out:
        if "ported" not in r["owner"]:
            continue
        via = re.search(r"ported via (\S+)", r["owner"])
        target = by_name.get(via.group(1)) if via else r
        if target is None:
            errors.append(f"ported via an unlisted function: {r['function']} ({r['owner']})")
        elif target["scalar"] != "generic":
            errors.append(f"marked ported but {target['function']} reads {target['scalar']} ({target['site']})")
    out.sort(key=lambda r: (r["site"].split(":")[0], r["function"]))
    text = "\n".join(head + ["\t".join(AUDIT_COLUMNS)] + ["\t".join(r[c] for c in AUDIT_COLUMNS) for r in out]) + "\n"
    if write:
        Path(path).write_text(text)
    else:
        sys.stdout.write(text)
    for e in errors:
        print(e, file=sys.stderr)
    return 1 if errors else 0


def annotate(census):
    return [locate(*row.split("\t")) for row in Path(census).read_text().splitlines()]


_cache = {}


def locate(rel, func, rows):
    """`(site, function, scalar, branches, rows)` for `func` defined in `rel`."""
    if rel not in _cache:
        _cache[rel] = definitions(ROOT / rel)
    name = func.rsplit("::", 1)[-1]
    owner = func.rsplit("::", 2)[-2] if func.count("::") >= 2 else ""
    found = [d for d in _cache[rel] if d[0] == name]
    if len(found) > 1 and owner:
        narrowed = [d for d in found if d[2] and re.search(rf"\b{re.escape(owner)}\b", d[2])]
        found = narrowed or found
    if not found:
        # A derived impl (`#[derive(Default)]`) has no `fn` to find.
        return (f"{rel}:?", func, "none", "?", rows)
    _, line, impl, sig, body = found[0]
    note = "" if len(found) == 1 else f" (+{len(found) - 1} same-name)"
    return (f"{rel}:{line}", f"{func}{note}", scalar(impl, sig, body), str(branches(body)), rows)


def main(argv):
    if argv[0] == "--audit":
        path, rest = argv[1], argv[2:]
        write = "--write" in rest
        census = [a for a in rest if a != "--write"][0]
        return audit(annotate(census), path, write)
    for row in annotate(argv[0]):
        print("\t".join(row))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
