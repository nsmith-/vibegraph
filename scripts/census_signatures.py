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

Usage: python3 scripts/census_signatures.py <census.tsv>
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
    generic = re.compile(r"\b\w+\s*:\s*(?:[\w:]+\s*\+\s*)*Real\b|LaneField|<F>")
    if generic.search(sig) or (impl and generic.search(impl)):
        return "generic"
    if "f64" in sig or "f64" in body or re.search(r"\bV\b|PhaseSpacePoint|FlavorRow", sig):
        return "f64"
    return "none"


def branches(body):
    code = re.sub(r"\"(?:\\.|[^\"\\])*\"", "", body)
    code = re.sub(r"\w+::<[^>]*>|<[\w:, &']*>", "", code)
    return len(COMPARE.findall(code)) + len(KEYWORD.findall(code))


def main(census):
    cache = {}
    for row in Path(census).read_text().splitlines():
        rel, func, rows = row.split("\t")
        if rel not in cache:
            cache[rel] = definitions(ROOT / rel)
        name = func.rsplit("::", 1)[-1]
        owner = func.rsplit("::", 2)[-2] if func.count("::") >= 2 else ""
        found = [d for d in cache[rel] if d[0] == name]
        if len(found) > 1 and owner:
            narrowed = [d for d in found if d[2] and re.search(rf"\b{re.escape(owner)}\b", d[2])]
            found = narrowed or found
        if not found:
            print(f"{rel}:?\t{func}\t?\t?\t{rows}")
            continue
        _, line, impl, sig, body = found[0]
        note = "" if len(found) == 1 else f" (+{len(found) - 1} same-name)"
        print(f"{rel}:{line}\t{func}{note}\t{scalar(impl, sig, body)}\t{branches(body)}\t{rows}")


if __name__ == "__main__":
    main(sys.argv[1])
