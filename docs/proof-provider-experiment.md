# Checking fresh policy literals offline

This is the experiment for [proposed ADR 0011][adr]. Run only on the trusted
repository fixtures. The programmes below use assertions, unchecked indexing
and unbounded laboratory parsers. They are neither verifier inputs nor
production implementations. No executable or dependency is added to Polean.

## What was checked

On Rocky Linux 10.2 x86-64, at Polean
`c51a55cb5010f3a6d2139d939c9d4b35305aca95`, the pinned Lean 4.35.0 archive
supplied all three kernels and `leanexport`. The prototype reads the
[seven IR fixtures](../examples/tenant-write/) directly. No Rego translation or
runtime conformance is claimed. Five bits, high to low, are same tenant, write,
admin, owner, locked. The independent allowed sets below cover all 224
decisions. Every unlisted vector must be denied.

| Policy             | Allowed decimal indices | First failed row per claim                   |
| ------------------ | ----------------------- | -------------------------------------------- |
| Reference          | 26, 28–31               | None                                         |
| Deny-all           | None                    | Admin availability 28, owner availability 26 |
| Admin-only         | 28–31                   | Owner availability 26                        |
| Locked-owner       | Reference plus 27       | Locked requires admin 27                     |
| Unowned-unlocked   | Reference plus 24       | Admin or owner 24                            |
| Non-write-admin    | Reference plus 20–23    | Write only 20                                |
| Cross-tenant-admin | Reference plus 12–15    | Tenant isolation 12                          |

_Table 1: Independent decisions and first witnesses by policy._

The enumerator chooses the first failure or proposes success for each
[registered claim](../examples/tenant-write/claims.json) in manifest order.
Lean's `sound` converts a successful Boolean fold into a proposition about
every listed row. `witness` requires reduction to false on the literal row.
Both take a proof by reflexivity. A wrong suggestion fails conversion. For
example, the Rust builder applies `witness` to the empty policy,
`Claim.adminAvail`, the row 11100 and `@Eq.refl Bool false`. For a positive
claim it applies `sound` to a new list of lists, claim and
`@Eq.refl Bool true`. No job theorem is in the release export.

The official job elaborates those applications and the existing audit worker
replays both modules. The other route builds core expressions directly from the
job data in Rust. Python interns the resulting application and constant nodes
against the export. Nanoda rejected duplicate expressions before interning,
even though Con-ron accepted that stream. The binder compares the exact 42
constructor trees, including ground levels, with expectations built separately
from the Rust emitter. Official syntax and its oracle share the Python
renderer. This is a differential control, short of an independent production
specification.

All three checked 35 positive and seven negative roots. The latter prove
failures on abstract rows only. Replace the stand-ins with E0's proof of
enumeration completeness, request abstraction and concrete reconstruction,
registered semantics and witness soundness. Repeat over admitted sources with
independent settlement and every oracle before considering adoption.

The claim order is hard-coded from the fixture manifest. The generator does not
validate the manifest. The worker takes statements from replay but collects
axioms from the imported environment. A comparison cannot establish that this
report is truthful. In particular, neither a missing dependency in the report
nor a shared renderer error is ruled out by these results.

## Measurements

| Payload or stage       | Compressed / installed bytes | Wall ms     | CPU ms      | Peak KiB        |
| ---------------------- | ---------------------------- | ----------- | ----------- | --------------- |
| Full Lean, elaboration | See below                    | 2819 / 891  | 3163 / 2667 | 483092 / 499800 |
| Full replay            | See below                    | 1416 / 1358 | 1162 / 1199 | 786792 / 797504 |
| Trim, elaboration      | 196400302 / 734977152        | 2586 / 1034 | 1892 / 1802 | 483364 / 489040 |
| Trim replay            | Included                     | 1477 / 1593 | 1221 / 1190 | 788364 / 787144 |
| Rust terms for Con-ron | Included                     | 22 / 29     | 22 / 21     | 23400 / 29300   |
| Con-ron verified       | 1459044 / 3958880            | 520 / 610   | 498 / 583   | 53804 / 50592   |
| Rust terms for Nanoda  | Included                     | 37 / 25     | 21 / 20     | 46644 / 50840   |
| Nanoda                 | 893183 / 2352640             | 169 / 167   | 154 / 155   | 50928 / 43484   |

_Table 2: Incremental payload and per-stage process measurements._

Python interning took 41 / 37 ms for Con-ron and 39 / 35 ms for Nanoda.

Each pair is first invocation after copying / immediate repeat, in fresh
processes with filesystem caches uncontrolled on a shared host. This is one
batch of 42 roots per invocation, not a latency guarantee. CPU is user plus
system. Linux `wait4` peak RSS includes launch overhead (and may inherit the
spawning process's high-water floor), not aggregate cgroup memory. The first
official stage includes elaboration and kernel checking. Replay includes axiom
collection and rendering. External checks include checking the entire prefix
each time. Separate Python interning times exclude independent binding. Python
discovery and source rendering took 239 ms together including uv startup. The
notebook does not isolate Python peak memory.

The full prefix measured 3,137,938,058 bytes by `du -sb`, excluding the
download cache, OPA, worker and 287,184-byte base module. Building the
118,698,648-byte audit executable with Lake took 93.5 s cold and 0.85 s cached.
The standalone, dependency-free `terms` workspace took 95.5 s wall time for
`time cargo build --release --offline`, including at least 90 s queued for a
shared compiler slot. User plus system time was 1.22 s. This excludes the
Polean admission frontend. Export took 2.81 s. CI must also budget target
builds, independent reproduction, packaging and differential negatives. No
hosted packaging job was run.

The full archive is 594,481,375 bytes. Other downloads are local tar estimates
with Zstandard level 3. Installed figures sum copied file lengths. They measure
increments over a hypothetical shared frontend. There is no CLI against which
to measure a linked binary delta. Exclude host libraries, Python orchestration,
notices, signatures, debug companions and OPA from these estimates. The
external payload includes the Rust emitter, checker, index, configuration and
export. The official trim includes the worker, base, Lean, shared libraries and
resources actually opened in tracing. The Linux loader, glibc and libgcc
dependencies remain host responsibilities. Neither trace nor export
demonstrates a globally minimal closure.

Job source occupied 24,366 bytes, its compiled module 35,976 and the audit
report 57,663. Exporting just `sound witness Eq.refl` pulled in 190
declarations and 443,964 bytes. The interned job added 13,493 bytes. Version
3.1.0 uses ordered newline-delimited JSON with separate name, level and
expression indices. The only exported axioms were `Quot.sound` and `propext`.
The report used those two or none. Nanoda needs its natural number extension
even for this closure. Disabling it rejected literal zero. Replacing the
explicit row list with the following equivalent enumeration grew the export to
1,083,780 bytes and Con-ron declined at `Nat.land` (unsupported division/modulo
environment). This is unresolved, never proof.

```lean
def rows := (List.range 32).map fun i =>
  Row.mk (i.testBit 4) (i.testBit 3) (i.testBit 2) (i.testBit 1) (i.testBit 0)
```

## Control results and limits

- Altering a Lean proposition while keeping the application failed type
  checking. The report comparator rejected a different tree, missing root,
  wrong build identity, additional axiom and synthetic native axiom.
- The external binder rejected substituted policies, a changed witness and
  an environment without job roots. Both kernels accepted the last stream.
  Con-ron refused both false proofs. Nanoda panicked (101), which gives no
  logical verdict. Both refused broken JSON. Missing executables failed without
  download. Digest comparisons detected checker mismatch and a renamed
  foundation. A directory inventory detected a synthetic shadow before loading.
  These are isolated controls. They do not address races, hostile modules or
  the full [environment tests][environment].
- A 1 ms deadline expired (124) on the official trim and both external
  routes. Normal runs had a 120 s process deadline. Child namespaces had no
  network, host PATH, compiler, elan or external Lean installation. Only the
  full baseline exposed the development tools via its own prefix. The lab
  parent supplied data and did orchestration outside the namespace. No systemd,
  output, memory, process-tree or cancellation qualification is implied. Repeat
  under ADR 0007, including memory and output exhaustion.
- The experiment installs fresh backend copies under a relocated mount.
  It cannot exercise a released frontend, real distribution package, single
  executable or binstall flow. See [ADR 0011][adr] for the blockers.

## Deferred end-to-end controls

The spike has no production settlement path or qualified package loader. At
4.3.2, repeat these tests against each candidate after the enforced boundary
and evidence regeneration exist. Use only repository-owned fixtures inside that
boundary. Keep submitted executable inputs excluded.

- For forged foundations, vary the body while preserving the name and type.
  Require the trusted manifest check to reject the changed closure before
  checking any job. For shadowing, place a competing foundation in a job
  directory. Require rejection before import and record resolved origins.
- Introduce an unexpected axiom behind a helper, then independently repeat
  with a native computation axiom in a controlled test build. Require
  transitive audit of the checked graph to identify each unapproved dependency
  and settlement to reject both roots.
- Substitute the checker alone, then the environment alone, including
  same-version rebuilds. Require a preflight failure for either mismatch, with
  no invocation or fallback. Repeat on installed packages at 5.2.2.
- Under ADR 0007, exhaust memory and output independently, then cancel a
  worker with descendants. Require bounded diagnostics, no accepted partial
  report, an empty scope and cleaned storage. Record the enforced reason and
  distinguish a controlled limit from a failed supervisor.

## Reproduction

Use a fresh checkout with the repository Rust nightly, Python 3.14 for
provisioning, uv with Python 3.14 for the notebook, jq, strace, bubblewrap, GNU
tar, timeout and zstd. Keep assertions enabled. Provisioning is online. Extract
the labelled blocks below from the repository root, then run the last block.
Use a new directory for every run. Do not supply external files.

```bash
set -euo pipefail
make tools PYTHON=python3.14
uv run --no-project --python 3.14 --with cuprum==0.1.0 python - <<'PY'
from pathlib import Path
import re
dest = Path("target/replay99")
dest.mkdir(parents=True)
text = Path("docs/proof-provider-experiment.md").read_text()
for name, body in re.findall(r"^### `([\w.]+)`\n\n```\w+\n(.*?)^```$", text, re.M | re.S):
    (dest / name).write_text(body)
PY
```

### `Base.lean`

```lean
inductive Atom where
  | t | w | a | o | l | u

inductive Claim where
  | tenant | write | locked | owner | adminAvail | ownerAvail

structure Row where
  t : Bool
  w : Bool
  a : Bool
  o : Bool
  l : Bool

def holds (r : Row) : Atom → Bool
  | .t => r.t
  | .w => r.w
  | .a => r.a
  | .o => r.o
  | .l => r.l
  | .u => !r.l

abbrev Policy := List (List Atom)

def allows (p : Policy) (r : Row) :=
  p.any fun rule => rule.all (holds r)

def testRow (p : Policy) (c : Claim) (r : Row) : Bool :=
  let d := allows p r
  match c with
  | .tenant => !d || r.t
  | .write => !d || r.w
  | .locked => !d || !r.l || r.a
  | .owner => !d || r.a || r.o
  | .adminAvail => !(r.t && r.w && r.a) || d
  | .ownerAvail => !(r.t && r.w && r.o && !r.l) || d

def rows := [
  Row.mk false false false false false,
  Row.mk false false false false true,
  Row.mk false false false true false,
  Row.mk false false false true true,
  Row.mk false false true false false,
  Row.mk false false true false true,
  Row.mk false false true true false,
  Row.mk false false true true true,
  Row.mk false true false false false,
  Row.mk false true false false true,
  Row.mk false true false true false,
  Row.mk false true false true true,
  Row.mk false true true false false,
  Row.mk false true true false true,
  Row.mk false true true true false,
  Row.mk false true true true true,
  Row.mk true false false false false,
  Row.mk true false false false true,
  Row.mk true false false true false,
  Row.mk true false false true true,
  Row.mk true false true false false,
  Row.mk true false true false true,
  Row.mk true false true true false,
  Row.mk true false true true true,
  Row.mk true true false false false,
  Row.mk true true false false true,
  Row.mk true true false true false,
  Row.mk true true false true true,
  Row.mk true true true false false,
  Row.mk true true true false true,
  Row.mk true true true true false,
  Row.mk true true true true true]

def Valid (p : Policy) (c : Claim) : Prop :=
  ∀ r ∈ rows, testRow p c r = true

def Refuted (p : Policy) (c : Claim) (r : Row) : Prop :=
  testRow p c r = false

theorem sound (p : Policy) (c : Claim)
    (h : rows.all (testRow p c) = true) : Valid p c :=
  List.all_eq_true.mp h

theorem witness (p : Policy) (c : Claim) (r : Row)
    (h : testRow p c r = false) : Refuted p c r := h
```

### `Cargo.toml`

```toml
[workspace]
[package]
name = "terms"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "terms"
path = "terms.rs"
```

### `terms.rs`

```rust
//! Emit new ground theorems over a fixed export. Trusted experiment inputs only.
use std::{collections::HashMap, io::stdin};

struct Terms {
    names: HashMap<String, usize>,
    next: usize,
    one: usize,
}

impl Terms {
    fn apply(&mut self, symbol: &str, args: &[usize]) -> usize {
        let name = self.names[symbol];
        let levels = match symbol {
            "List" | "List.cons" | "List.nil" => "0".to_owned(),
            "Eq.refl" => self.one.to_string(),
            _ => String::new(),
        };
        let mut f = self.next;
        println!(r#"{{"ie":{f},"const":{{"name":{name},"us":[{levels}]}}}}"#);
        for a in args {
            self.next += 1;
            println!(r#"{{"ie":{},"app":{{"fn":{f},"arg":{a}}}}}"#, self.next);
            f = self.next;
        }
        self.next += 1;
        f
    }

    fn list(&mut self, ty: usize, items: &[usize]) -> usize {
        let mut tail = self.apply("List.nil", &[ty]);
        for &item in items.iter().rev() {
            tail = self.apply("List.cons", &[ty, item, tail]);
        }
        tail
    }

    fn root(&mut self, id: usize, line: &str) {
        let fields: Vec<_> = line.split_whitespace().collect();
        let atom = self.apply("Atom", &[]);
        let rule = self.apply("List", &[atom]);
        let mut rules = Vec::new();
        for word in &fields[2..] {
            let atoms: Vec<_> = word.chars().map(|c| self.apply(&format!("Atom.{c}"), &[])).collect();
            rules.push(self.list(atom, &atoms));
        }
        let policy = self.list(rule, &rules);
        let claim = self.apply(fields[0], &[]);
        let mut args = vec![policy, claim];
        let (goal, lemma, bit) = if fields[1] == "-" {
            ("Valid", "sound", "Bool.true")
        } else {
            let bits: Vec<_> = fields[1].chars().map(|b| self.apply(
                match b { '0' => "Bool.false", '1' => "Bool.true", _ => panic!() }, &[]
            )).collect();
            args.push(self.apply("Row.mk", &bits));
            ("Refuted", "witness", "Bool.false")
        };
        let ty = self.apply(goal, &args);
        let boolean = self.apply("Bool", &[]);
        let value = self.apply(bit, &[]);
        args.push(self.apply("Eq.refl", &[boolean, value]));
        let proof = self.apply(lemma, &args);
        println!(r#"{{"in":{id},"str":{{"pre":0,"str":"root{id}"}}}}"#);
        println!(concat!(r#"{{"thm":{{"name":{0},"all":[{0}],"levelParams":[],"#,
            r#""type":{1},"value":{2}}}}}"#), id, ty, proof);
    }
}

fn main() {
    let mut input = stdin().lines().map(Result::unwrap);
    let mut terms = Terms {
        names: HashMap::new(),
        next: input.next().unwrap().parse().unwrap(),
        one: input.next().unwrap().parse().unwrap(),
    };
    let start: usize = input.next().unwrap().parse().unwrap();
    for line in input.by_ref().take_while(|s| !s.is_empty()) {
        let (k, v) = line.split_once(' ').unwrap();
        terms.names.insert(k.to_owned(), v.parse().unwrap());
    }
    for (i, line) in input.enumerate() {
        terms.root(start + i, &line);
    }
}
```

### `jobs.py`

```python
#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Generate trusted fixture jobs and a separate statement oracle."""
import json
from pathlib import Path

base = Path("base.ndjson").read_bytes()
data = [json.loads(line) for line in base.splitlines()]
names = {0: ""}
for d in data:
    if "in" in d:
        part = d.get("str", d.get("num"))
        prefix = names[part["pre"]]
        names[d["in"]] = (prefix + "." if prefix else "") + str(part.get("str", part.get("i")))
start = max(names) + 1
indices = [max(d["ie"] for d in data if "ie" in d) + 1, next(d["il"] for d in data if d.get("succ") == 0), start]
header = [str(n) for n in indices] + [f"{v} {k}" for k, v in names.items() if v and not any(c.isspace() for c in v)]
Path("index").write_text("\n".join(header) + "\n\n")
print("axioms", [names[d["axiom"]["name"]] for d in data if "axiom" in d])

def term(name, *args):
    """Build both ordinary Lean syntax and the expected audit tree."""
    levels = [0] if name.startswith("List") else []
    tree = {"const": name.split("."), "levels": levels}
    for _, arg in args:
        tree = {"app": [tree, arg]}
    text = ("@" if levels else "") + name
    return ("(" + " ".join([text] + [a for a, _ in args]) + ")", tree)

def sequence(ty, items):
    """Use ground constructors, preserving order."""
    result = term("List.nil", ty)
    for item in reversed(items):
        result = term("List.cons", ty, item, result)
    return result

fixtures = Path("../../examples/tenant-write")
baseline = {26, 28, 29, 30, 31}
oracle = {"baseline": baseline, "deny-all": set(), "admin-only": baseline - {26},
          "locked-owner": baseline | {27}, "unowned-unlocked": baseline | {24},
          "non-write-admin": baseline | set(range(20, 24)), "cross-tenant-admin": baseline | set(range(12, 16))}
atoms = dict(zip("same_tenant write_action admin_role owns_resource locked unlocked".split(), "twaolu", strict=True))
claims = "tenant write locked owner adminAvail ownerAvail".split()
jobs, expected, source = [], {}, ["import Base"]
for label, allowed in oracle.items():
    folder = fixtures if label == "baseline" else fixtures / "mutations" / label
    words = ["".join(atoms[a] for a in rule) for rule in json.loads((folder / "policy.json").read_text())["rules"]]
    rules = [sequence(term("Atom"), [term("Atom." + a) for a in word]) for word in words]
    policy = sequence(term("List", term("Atom")), rules)
    failures = [None] * 6
    for i in range(32):
        bits = f"{i:05b}"
        t, w, a, o, l = [b == "1" for b in bits]
        facts = dict(zip("twaolu", [t, w, a, o, l, not l], strict=True))
        d = i in allowed
        assert d == any(all(facts[x] for x in word) for word in words)
        checks = [not d or t, not d or w, not d or not l or a, not d or a or o,
                  not (t and w and a) or d, not (t and w and o and not l) or d]
        for j, ok in enumerate(checks):
            if not ok and failures[j] is None:
                failures[j] = bits
    for claim, bits in zip(claims, failures, strict=True):
        name = f"root{start + len(jobs)}"
        jobs.append(" ".join(["Claim." + claim, bits or "-", *words]))
        args = [policy, term("Claim." + claim)]
        if bits:
            args.append(term("Row.mk", *(term(["Bool.false", "Bool.true"][int(b)]) for b in bits)))
        goal, tree = term("Refuted" if bits else "Valid", *args)
        expected[name] = tree
        proof = "witness" if bits else "sound"
        source.append(f"theorem {name} : {goal} := {proof} {' '.join(x for x, _ in args)} rfl")
Path("jobs").write_text("\n".join(jobs) + "\n")
Path("Job.lean").write_text("\n".join(source) + "\n")
Path("expected").write_text(json.dumps(expected))
```

### `intern.py`

```python
#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Intern the Rust suffix against the release expression table."""
import json
from pathlib import Path

def key(d):
    """Use only the two expression forms emitted by terms."""
    if "app" in d:
        return ("app", d["app"]["fn"], d["app"]["arg"])
    c = d["const"]
    return ("const", c["name"], *c["us"])

def intern(base, suffix):
    """Return one canonical index per identical expression."""
    data = [json.loads(line) for line in base.splitlines()]
    seen = {key(d): d["ie"] for d in data if "ie" in d and ("app" in d or "const" in d)}
    cursor = max(d["ie"] for d in data if "ie" in d) + 1
    ids, out = {}, bytearray()
    for line in suffix.splitlines():
        d = json.loads(line)
        if "app" in d:
            d["app"] = {k: ids[v] for k, v in d["app"].items()}
        if "ie" in d:
            k = key(d)
            ids[d["ie"]] = seen.get(k, cursor)
            if k in seen:
                continue
            seen[k] = d["ie"] = cursor
            cursor += 1
        if "thm" in d:
            for field in ("type", "value"):
                d["thm"][field] = ids[d["thm"][field]]
        out.extend((json.dumps(d, separators=(",", ":")) + "\n").encode())
    return bytes(out)

if __name__ == "__main__":
    prefix = Path("base.ndjson").read_bytes()
    Path("all.ndjson").write_bytes(prefix + intern(prefix, Path("suffix").read_bytes()))
```

### `binding.py`

```python
#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Compare the generated suffix with the independently built ground trees."""
import json

def bound(prefix, stream, expected):
    """For trusted generated records only. Never parse submitted evidence."""
    if not stream.startswith(prefix):
        return False
    names, expressions, roots = {0: []}, {}, []

    def tree(i):
        d = expressions[i]
        if "const" in d:
            c = d["const"]
            return {"const": names[c["name"]], "levels": c["us"]}
        return {"app": [tree(d["app"][field]) for field in ("fn", "arg")]}

    for line in stream.splitlines():
        d = json.loads(line)
        if "in" in d:
            part = d.get("str", d.get("num"))
            names[d["in"]] = names[part["pre"]] + [part.get("str", part.get("i"))]
        if "ie" in d:
            expressions[d["ie"]] = d
    for line in stream[len(prefix):].splitlines():
        d = json.loads(line)
        if "thm" in d:
            thm = d["thm"]
            if thm["levelParams"]:
                return False
            roots.append((names[thm["name"]], tree(thm["type"])))
        elif not ("in" in d or ("ie" in d and ("const" in d or "app" in d))):
            return False
    return roots == [([k], v) for k, v in expected.items()]
```

### `measure.py`

```python
#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["cuprum==0.1.0"]
# ///
"""Measure trusted fixtures in new network namespaces, with no host tools."""
import json
import os
import re
import shutil
from cuprum import Program, ProgramCatalogue, ProjectSettings, scoped, sh
import time
from pathlib import Path

here = Path.cwd()
lean = Path(os.environ["L"])
audit = Path("../../lean/.lake/build/bin/polean-audit").resolve()
expected = json.loads(Path("expected").read_text())

tar, timeout, sandbox = map(Program, ("tar", "timeout", "bwrap"))
catalogue = ProgramCatalogue(projects=(ProjectSettings(
    name="measurement", programs=(tar, timeout, sandbox), documentation_locations=(), noise_rules=(),
),))

def invoke(program, *args):
    """Only trusted fixed laboratory commands may call this function."""
    with scoped(allowlist=catalogue.allowlist):
        make = sh.make(program, catalogue=catalogue)
        return make(*map(str, args)).run_sync()

def install(folder, items):
    """Copy the measured payload to a fresh prefix."""
    for src, dst in items:
        path = folder / dst
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(src, path)
    files = sorted(p for p in folder.rglob("*") if p.is_file())
    archive = folder.with_suffix(".zst")
    result = invoke(tar, "--sort=name", "-I", "zstd -3", "-cf", archive, folder)
    assert result.exit_code == 0, result.stderr
    print(folder, sum(p.stat().st_size for p in files), archive.stat().st_size, flush=True)

def run(folder, command, payload=b"", fail=False, limit="120"):
    """Report child wall milliseconds, CPU milliseconds and peak KiB."""
    workspace = "official-work" if command[0].endswith(("lean", "audit", "lake")) else "work"
    cmd = ["bwrap", "--unshare-net", "--die-with-parent", "--clearenv", "--ro-bind", "/usr/lib64", "/lib64",
           "--proc", "/proc", "--dev", "/dev", "--ro-bind", folder, "/opt", "--bind", here / workspace, "/w",
           "--chdir", "/w", "--setenv", "LEAN_SYSROOT", "/opt", "--setenv", "LEAN_PATH", "/w",
           *(["--ro-bind", audit, "/audit"] if folder == lean else []), *command]
    start = time.monotonic()
    # Isolate each wait4 reading from previous invocations in this interpreter.
    pid = os.fork()
    if pid == 0:
        try:
            with Path("input").open("w+b") as incoming:
                incoming.write(payload)
                incoming.seek(0)
                os.dup2(incoming.fileno(), 0)
                result = invoke(timeout, limit, *cmd)
            Path("output").write_text(result.stdout)
            if result.stderr:
                print(result.stderr, flush=True)
            os._exit(result.exit_code)
        except Exception:
            import traceback
            traceback.print_exc()
            os._exit(125)
    _, status, usage = os.wait4(pid, 0)
    code = os.waitstatus_to_exitcode(status)
    assert code in {0, 1, 3, 101, 124}
    print(folder.name, command[0], code, round(1000 * (time.monotonic() - start)),
          round(1000 * (usage.ru_utime + usage.ru_stime)), usage.ru_maxrss, flush=True)
    if limit != "120":
        assert code == 124
    else:
        assert code != 124
    assert (code != 0) == fail
    return Path("output").read_bytes()

def accepted(report):
    """Fixture-only comparisons, no evidence ingestion."""
    roots = report["roots"]
    return (report["githash"] == "eb6cafb7290e8bd5f2937522d8d804f58f02bafc"
            and report["module"] == ["Job"]
            and report["replay"] == {"status": "accepted", "modules": [["Base"], ["Job"]]}
            and [r["name"] for r in roots] == [[n] for n in expected]
            and all(r["declaration"]["kind"] == "theorem"
                    and r["declaration"]["statement"] == expected[r["name"][0]]
                    and all(a in [["propext"], ["Quot", "sound"]] for a in r["declaration"]["axioms"])
                    for r in roots))

def official():
    """Trace-derived payload plus the same worker and semantics."""
    Path("official-work").mkdir(exist_ok=True)
    paths = {Path("bin/lean")}
    for trace in ["lean.trace", "audit.trace"]:
        for name in re.findall(r'openat\(AT_FDCWD, "([^"]+)", .*?\) = \d+', Path(trace).read_text()):
            path = Path(name).resolve()
            if path.is_relative_to(lean) and path.is_file():
                paths.add(path.relative_to(lean))
    trim = Path("trim")
    install(trim, [(lean / p, p) for p in paths] + [(audit, "audit"), ("Base.olean", "Base.olean")])
    shutil.copy("Job.lean", "official-work")
    for folder in [lean, trim.resolve()]:
        shutil.copy("Base.olean" if folder == lean else trim / "Base.olean", "official-work")
        Path("official-work/Job.olean").unlink(missing_ok=True)
        for _ in range(2):
            run(folder, ["/opt/bin/lean", "-o", "Job.olean", "Job.lean"])
            report = json.loads(run(folder, ["/audit" if folder == lean else "/opt/audit", "Job", *expected]))
            assert accepted(report)
    work = Path("official-work")
    def clean():
        """Only the fixed job and base may occupy this fixture directory."""
        return {p.name for p in work.iterdir()} == {"Job.lean", "Base.olean", "Job.olean"}
    assert clean()
    shadow = work / "Init.olean"
    shadow.write_bytes(b"fixture")
    assert not clean()
    shadow.unlink()
    source = (work / "Job.lean").read_text()
    wrong = source.replace("Claim.tenant", "Claim.write", 1)
    assert wrong != source
    (work / "Wrong.lean").write_text(wrong)
    error = run(trim.resolve(), ["/opt/bin/lean", "Wrong.lean"], fail=True)
    assert b"mismatch" in error.lower()
    identity = json.loads(Path("../../toolchain-pins.json").read_text())["lean"]["identity"]
    assert run(trim.resolve(), ["/opt/bin/lean", "--version"]).decode().strip() == identity
    run(trim.resolve(), ["/opt/bin/lake"], fail=True)
    run(trim.resolve(), ["/opt/bin/lean", "Job.lean"], fail=True, limit="0.001")
    assert not accepted(dict(report, githash="wrong"))
    assert not accepted(dict(report, roots=report["roots"][1:]))
    for bad in [["extra"], ["helper", "_native", "ax"]]:
        copy = json.loads(json.dumps(report))
        copy["roots"][0]["declaration"]["axioms"].append(bad)
        assert not accepted(copy)
    report["roots"][0]["declaration"]["statement"] = expected[list(expected)[1]]
    assert not accepted(report)


if __name__ == "__main__":
    official()
```

### `all.json`

```json
{
  "export_file_path": "all.ndjson",
  "permitted_axioms": [
    "propext",
    "Quot.sound"
  ],
  "unpermitted_axiom_hard_error": true,
  "nat_extension": true
}
```

### `external.py`

```python
#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["cuprum==0.1.0"]
# ///
"""Exercise installed checker payloads and negative controls."""
from hashlib import sha256
from intern import intern
from binding import bound
from pathlib import Path
import time
from measure import expected, install, lean, run

Path("work").mkdir(exist_ok=True)
base = Path("base.ndjson").read_bytes()
jobs = Path("jobs").read_bytes()
for checker, digest in [
    ("con-ron", "60f4ca9fb9436c323789fa49aae33af6dcd1b9b54b43a66b461779ce79fd8eec"),
    ("nanoda_bin", "cbf13950fc4a48f635a0beceeb5ed32dd82568b870cfd081b6391c1f2cf02ba5"),
]:
    folder = Path("pkg-" + checker)
    items = [(lean / "bin" / checker, "check"), ("target/release/terms", "terms"),
             ("base.ndjson", "base"), ("index", "index"), ("all.json", "config")]
    install(folder, items)
    def matches(path, wanted):
        """Compare bytes before use in this trusted laboratory."""
        return path.is_file() and sha256(path.read_bytes()).hexdigest() == wanted
    env_id = "02e33d605b440e9f27e64e9b530b4360bd6abe380a3a23019468f93db2fa59e8"
    assert matches(folder / "check", digest) and matches(folder / "base", env_id)
    assert not matches(folder / "missing", digest) and not matches(folder / "check", env_id)
    path = Path("work/all.ndjson")
    path.write_bytes(base.replace(b'"Atom"', b'"Fake"'))
    assert not matches(path, env_id)
    command = ["/opt/check", "--verified", "--jobs=1", "all.ndjson"] if checker == "con-ron" else [
        "/opt/check", "/opt/config"]
    def build(batch):
        """Construct new terms and intern against the installed prefix."""
        raw = run(folder.resolve(), ["/opt/terms"], (folder / "index").read_bytes() + batch)
        begin = time.monotonic()
        prefix = (folder / "base").read_bytes()
        path.write_bytes(prefix + intern(prefix, raw))
        print("intern ms", round(1000 * (time.monotonic() - begin)), flush=True)
    run(folder.resolve(), ["/opt/missing"], fail=True)
    for _ in range(2):
        build(jobs)
        assert bound(base, path.read_bytes(), expected)
        run(folder.resolve(), command)
    run(folder.resolve(), command, fail=True, limit="0.001")
    path.write_bytes(b"{broken\n")
    run(folder.resolve(), command, fail=True)
    build(jobs.replace(b"Claim.tenant - twa twou", b"Claim.tenant - wa twou", 1))
    assert not bound(base, path.read_bytes(), expected)
    run(folder.resolve(), command, fail=True)
    build(jobs.replace(b"Claim.adminAvail 11100", b"Claim.adminAvail 00000", 1))
    assert not bound(base, path.read_bytes(), expected)
    run(folder.resolve(), command, fail=True)
    path.write_bytes(base)
    assert not bound(base, path.read_bytes(), expected)
    run(folder.resolve(), command)
```

### Run the experiment

Use Bash from the repository root. Nanoda panic diagnostics on the two invalid
terms are expected. Check the process statuses in the output. The notebook
prints payload sizes, then folder, command, status, wall milliseconds, CPU
milliseconds and peak KiB for each invocation.

```bash
set -euo pipefail
unset PYTHONOPTIMIZE
export L="$PWD/.polean/tools/lean/$(jq -r .lean.sha256 toolchain-pins.json)"
export PATH="$L/bin:$PATH"
(cd lean && time lake build polean-audit)
cd target/replay99
export LEAN_SYSROOT="$L" LEAN_PATH=.
jq -c . all.json >config.tmp && mv config.tmp all.json
time cargo build --release --offline
lean -o Base.olean Base.lean
time leanexport Base -- sound witness Eq.refl >base.ndjson
time uv run --offline --python 3.14 --script jobs.py
strace -f -e openat -o lean.trace lean -o Job.olean Job.lean
strace -f -e openat -o audit.trace ../../lean/.lake/build/bin/polean-audit Job $(jq -r 'keys[]' expected) >report
uv run --offline --python 3.14 --script measure.py
uv run --offline --python 3.14 --script external.py
```

[adr]: adrs/adr-0011-proof-provider-distribution.md
[environment]: lean-environment-integrity-findings.md
