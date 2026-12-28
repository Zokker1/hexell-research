"""The benchmark bench of Hexell Research (docs/EVALUATION.md, decision D51).

Commands:
  check [--online]   the structure of the question series; --online looks up the identifiers of the key works in registries
  lock               records the hash of the question series after the user's approval
  run                runs arm A, B or C for the chosen questions (a paid model requires --allow-paid)
  dry                starts the application and checks the settings of arm C without calling a model
  import             imports a C run made outside the bench
  prepare RUN_ID     check of the sources, samples, funnel, blind reports and assessment templates
  passages RUN_ID    shows the evaluator the best-matching passages of the cited sources
  summary RUN_ID...  calculates the result table from the assessed runs

The keys and values of the saved files are in Finnish because the locked question series and the recorded runs use them.
The README has a glossary of them.

The key points and key works are only the evaluator's material. They are never sent to the arms.
"""
import argparse, hashlib, html, json, os, random, re, shutil, sqlite3, statistics, subprocess, sys, tempfile, time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
QUESTIONS = HERE / "questions.json"
LOCK = HERE / "lock.json"
# The names of the subsets on the command line and in the locked question series.
SUBSETS = {"development": "kehitys", "test": "testi"}
RUNS = HERE / "runs"
sys.path.insert(0, str(HERE))
ARMS = ("A", "B", "C")
FIELDS = {"lääketiede", "tekoäly", "ympäristö", "talous"}
TYPES = {"vaikutus", "tilannekatsaus", "vertailu", "väärä oletus", "näytön puute"}
# "ei tarkistettavissa" (cannot be checked): the evaluator did not get the text of the source. Such claims are left out of the denominator of the shares and shown separately.
SUPPORT = ("tukee", "osittain", "ei tue", "puuttuu", "ei tarkistettavissa")
IDENTIFIER = re.compile(r"^(doi:10\.\d{4,9}/\S+|arxiv:\d{4}\.\d{4,5}|pmid:\d+|nct:NCT\d{8}|url:https?://\S+)$")


def load(path=None):
    return json.loads(Path(path or QUESTIONS).read_text(encoding="utf-8"))


def digest(path=None):
    return hashlib.sha256(Path(path or QUESTIONS).read_bytes()).hexdigest()


# ---------- question series ----------

def check_structure(d):
    """Returns the errors. An empty list = the series is valid."""
    v = []
    qs = d.get("kysymykset")
    if not isinstance(qs, list) or not qs:
        return ["the questions are missing"]
    ids = [q.get("id") for q in qs]
    if len(set(ids)) != len(ids):
        v.append("the identifiers of the questions are repeated")
    for q in qs:
        n = q.get("id", "?")
        if q.get("joukko") not in ("kehitys", "testi"): v.append(f"{n}: set")
        if q.get("ala") not in FIELDS: v.append(f"{n}: field")
        if q.get("tyyppi") not in TYPES: v.append(f"{n}: type")
        if not isinstance(q.get("tuore"), bool): v.append(f"{n}: recent")
        if not str(q.get("kysymys", "")).strip().endswith("?"): v.append(f"{n}: question")
        if q.get("tyyppi") == "väärä oletus" and not q.get("oletus"): v.append(f"{n}: the assumption is missing")
        ps = {p.get("id") for p in q.get("perusteokset", [])}
        if len(ps) != len(q.get("perusteokset", [])): v.append(f"{n}: the identifiers of the key works are repeated")
        for p in q.get("perusteokset", []):
            if not IDENTIFIER.match(str(p.get("tunniste", ""))): v.append(f"{n}/{p.get('id')}: identifier {p.get('tunniste')}")
            if not p.get("nimi"): v.append(f"{n}/{p.get('id')}: name")
        ks = q.get("keskeiset", [])
        if [k.get("id") for k in ks] != [f"k{i}" for i in range(1, 7)]: v.append(f"{n}: there must be six key points (k1–k6)")
        for k in ks:
            if not k.get("teksti"): v.append(f"{n}/{k.get('id')}: text")
            for r in k.get("perusteokset", []):
                if r not in ps: v.append(f"{n}/{k.get('id')}: unknown key work {r}")
    for subset in ("kehitys", "testi"):
        js = [q for q in qs if q.get("joukko") == subset]
        if len(js) != 8: v.append(f"{subset}: {len(js)} questions, there must be 8")
        if {q.get("ala") for q in js} != FIELDS: v.append(f"{subset}: not all fields are included")
        for t in ("väärä oletus", "näytön puute"):
            if not any(q.get("tyyppi") == t for q in js): v.append(f"{subset}: no question of type {t}")
        if not any(q.get("tuore") for q in js): v.append(f"{subset}: no recent question")
    return v


def as_reference(p):
    """The identifier of a key work into the form understood by the source checker."""
    kind, value = p["tunniste"].split(":", 1)
    return {"doi": f"{p['nimi']}. https://doi.org/{value}", "arxiv": f"{p['nimi']}. arXiv:{value}", "nct": f"{p['nimi']}. {value}",
            "pmid": f"{p['nimi']}. https://pubmed.ncbi.nlm.nih.gov/{value}/", "url": f"{p['nimi']}. {value}"}[kind]


def cmd_check(a):
    d = load()
    errors = check_structure(d)
    for x in errors:
        print("ERROR", x)
    lock = json.loads(LOCK.read_text(encoding="utf-8")) if LOCK.exists() else None
    print(f"{len(d['kysymykset'])} questions · state {d.get('tila')} · hash {digest()[:16]} · lock {'matches' if lock and lock['sha256'] == digest() else 'is missing or does not match'}")
    if a.online:
        import sources
        for q in d["kysymykset"]:
            for p in q["perusteokset"]:
                r = sources.check(as_reference(p))
                ok = r.get("tila") == 200
                by_hand = not ok and bool(p.get("tarkistus"))
                errors += [] if ok or by_hand else [f"{q['id']}/{p['id']}: {p['tunniste']} state {r.get('tila')}"]
                print(f"{'OK ' if ok else 'BY HAND' if by_hand else 'NO '} {q['id']}/{p['id']} {r.get('tila')} {r.get('rekisteri')} {r.get('rekisterin_vuosi')} | {(r.get('rekisterin_otsikko') or '')[:110]}")
                if ok and a.record_titles and r.get("rekisterin_otsikko"):
                    p["otsikko"] = html.unescape(re.sub(r"\s+[-|]\s+[^-|]*$", "", r["rekisterin_otsikko"]) if r.get("rekisteri") == "sivu" else r["rekisterin_otsikko"]).rstrip("*").strip()
        if a.record_titles:
            if d.get("tila") != "luonnos":
                print("Titles are recorded only in a draft."); return 1
            QUESTIONS.write_text(json.dumps(d, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    return 1 if errors else 0


def cmd_lock(a):
    d = load()
    if check_structure(d):
        print("The series has errors, not locked."); return 1
    if d.get("tila") != "hyväksytty":
        print("The user's approval is missing: the state must be 'hyväksytty' (approved) before locking."); return 1
    LOCK.write_text(json.dumps({"sha256": digest(), "lukittu": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                                 "kysymyksia": len(d["kysymykset"])}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print("Locked", digest()); return 0


def lock_ok():
    return LOCK.exists() and json.loads(LOCK.read_text(encoding="utf-8"))["sha256"] == digest()


# ---------- runs ----------

def is_free(service, model):
    return service == "openrouter" and re.fullmatch(r"[^:/\s]+/[^:/\s]+:free", model) is not None


def choose(d, subset, names):
    qs = d["kysymykset"]
    if names:
        known = {q["id"]: q for q in qs}
        missing = [n for n in names if n not in known]
        if missing: raise SystemExit("Unknown questions: " + ", ".join(missing))
        return [known[n] for n in names]
    return [q for q in qs if subset is None or q["joukko"] == subset]


def application():
    # Only the development build: the release build ignores HEXEL_TEST_HOME and would open the user's own profile.
    p = ROOT / "target/debug/hexel-research.exe"
    if p.exists(): return p
    raise SystemExit("target/debug/hexel-research.exe is missing: cargo build --locked -p hexel-research --features custom-protocol")


def bench_program():
    for p in (ROOT / "target/release/hexell-bench.exe", ROOT / "target/debug/hexell-bench.exe"):
        if p.exists(): return p
    raise SystemExit("hexell-bench.exe is missing: cargo build --locked -p hexel-bench")


def extract_material(database):
    """The information needed for the funnel from the test profile's library. The database is the bench's own test profile."""
    c = sqlite3.connect(f"file:{Path(database).as_posix()}?mode=ro", uri=True)
    rows = lambda kind: [(k, json.loads(v)) for k, v in c.execute("select key, value from library where kind=?", (kind,))]
    out = {
        "osumat": [{"url": k, "otsikko": v} for k, v in rows("named")],
        "doit": [{"url": k, "doi": v} for k, v in rows("doi")],
        "karsitut": [{"url": k, "otsikko": v.get("title"), "syy": v.get("reason")} for k, v in rows("skip")],
        "sivuseikat": [{"url": k, "otsikko": v.get("title")} for k, v in rows("aside")],
        "sivut": [{"url": k, "tila": v.get("status"), "otsikko": v.get("title"), "doi": v.get("doi"), "muistiinpanoja": v.get("notes"), "syy": v.get("reason")} for k, v in rows("page")],
        # The source of a note is a passage: address, paragraph and version of the page.
        "muistiinpanot": [{"lahde": (v.get("source") or {}).get("url") if isinstance(v.get("source"), dict) else v.get("source"),
                           "vaite": v.get("claim"), "lainaus": v.get("quote")} for _, v in rows("note")],
        "haut": [{"haku": v.get("query"), "tila": v.get("status"), "osumia": v.get("hits"), "palvelu": v.get("engine")} for _, v in rows("query")],
    }
    c.close()
    return out


def run_c(q, folder, service, model, profile, reserve=0):
    profile.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "HEXEL_TEST_HOME": str(profile)}
    env.pop("HEXEL_OFFLINE", None)
    if reserve: env["HEXELL_RESERVE"] = str(reserve)
    with open(folder / "ajo.log", "w", encoding="utf-8") as log:
        r = subprocess.run(["node", str(HERE / "driver.mjs"), q["kysymys"], service, model, str(application()), "run"], env=env, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT)
    meta = json.loads((profile / "driver.json").read_text(encoding="utf-8")) if (profile / "driver.json").exists() else {}
    for name in ("raportti.md", "kirjasto.json"):
        if (profile / name).exists(): shutil.copy2(profile / name, folder / name)
    if (profile / "library.sqlite").exists():
        (folder / "aineisto.json").write_text(json.dumps(extract_material(profile / "library.sqlite"), ensure_ascii=False, indent=1), encoding="utf-8")
    costs = meta.get("kulut") or [0, 0]
    return {"vaihe": meta.get("vaihe"), "syy": meta.get("syy"), "virhe": meta.get("virhe"), "kesto_s": meta.get("kesto_s"),
            "kutsut": costs[0], "kulu_usd": costs[1] / 1e6, "lupa": meta.get("lupa"), "asetukset": meta.get("asetukset"), "paluukoodi": r.returncode,
            "jaljella": meta.get("jaljella"), "kiintio": bool(meta.get("kiintio"))}


def cmd_dry(a):
    """A dry run of arm C: the application starts, the settings and the consent text are checked, but no study is started and no model is called."""
    q = {x["id"]: x for x in load()["kysymykset"]}[a.question]
    profile = Path(tempfile.gettempdir()) / "hexell-bench" / f"dry-{int(time.time())}"
    profile.mkdir(parents=True)
    env = {**os.environ, "HEXEL_TEST_HOME": str(profile)}
    env.pop("HEXEL_OFFLINE", None)
    r = subprocess.run(["node", str(HERE / "driver.mjs"), q["kysymys"], a.service, a.model, str(application())], env=env, capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    meta = json.loads((profile / "driver.json").read_text(encoding="utf-8")) if (profile / "driver.json").exists() else {}
    print(r.stdout[-2000:])
    print(json.dumps({k: meta.get(k) for k in ("vaihe", "virhe", "asetukset", "lupa", "arvio")}, ensure_ascii=False, indent=1))
    shutil.rmtree(profile, ignore_errors=True)
    return 0 if meta.get("vaihe") == "tarkistettu" else 1


def run_ab(arm, q, folder, service, model, d):
    task = folder / "task.json"
    task.write_text(json.dumps({"kysymys": q["kysymys"], "kehote_A": d["kehote_A"]}, ensure_ascii=False), encoding="utf-8")
    env = {k: v for k, v in os.environ.items() if k != "HEXEL_OFFLINE"}
    with open(folder / "ajo.log", "w", encoding="utf-8") as log:
        r = subprocess.run([str(bench_program()), arm, service, model, str(task), str(folder)], env=env, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT)
    task.unlink()
    meta = json.loads((folder / "tulos.json").read_text(encoding="utf-8")) if (folder / "tulos.json").exists() else {}
    return {**meta, "paluukoodi": r.returncode}


def cmd_run(a):
    d = load()
    if not lock_ok() and not a.draft:
        print("The question series has not been locked or it has changed after locking. A trial without locking: --draft."); return 1
    if not is_free(a.service, a.model) and not a.allow_paid:
        print(f"{a.service}/{a.model} is not a free model. A paid run requires the user's permission and the option --allow-paid."); return 2
    if not re.fullmatch(r"[a-z0-9-]+", a.run_id):
        print("Identifier: lower-case letters, digits and a dash."); return 1
    target = RUNS / a.run_id
    target.mkdir(parents=True, exist_ok=True)
    setup = {"tunnus": a.run_id, "palvelu": a.service, "malli": a.model, "kysymyssarja": digest(), "lukittu": lock_ok()}
    previous = target / "asetelma.json"
    if previous.exists() and {k: v for k, v in json.loads(previous.read_text(encoding="utf-8")).items() if k != "lukittu"} != {k: v for k, v in setup.items() if k != "lukittu"}:
        print("The identifier already has runs with a different setup. Choose a new identifier."); return 1
    previous.write_text(json.dumps(setup, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    profiles = Path(tempfile.gettempdir()) / "hexell-bench" / a.run_id
    for q in choose(d, SUBSETS.get(a.subset), a.questions.split(",") if a.questions else None):
        for n in range(1, a.repeats + 1):
            folder = target / f"{a.arm}-{q['id']}-{n}"
            if (folder / "meta.json").exists():
                print("already finished:", folder.name); continue
            folder.mkdir(exist_ok=True)
            print(time.strftime("%H:%M:%S"), "starting", folder.name, flush=True)
            began = datetime.now(timezone.utc).isoformat(timespec="seconds")
            result = run_c(q, folder, a.service, a.model, profiles / folder.name, a.reserve) if a.arm == "C" else run_ab(a.arm, q, folder, a.service, a.model, d)
            if result.get("kiintio"):
                # The study was not started and the model was not called: this is not a failed run, but it is run when the quota has been reset.
                shutil.rmtree(folder, ignore_errors=True); shutil.rmtree(profiles / folder.name, ignore_errors=True)
                print(time.strftime("%H:%M:%S"), folder.name, f"waiting: {result.get('jaljella')} of the daily quota left, {a.reserve} needed", flush=True)
                return 3
            meta = {"varsi": a.arm, "kysymys": q["id"], "toisto": n, "palvelu": a.service, "malli": a.model, "alku": began,
                    "loppu": datetime.now(timezone.utc).isoformat(timespec="seconds"), "sovellus_sha256": hashlib.sha256(application().read_bytes()).hexdigest(), **result}
            if not (folder / "raportti.md").exists():
                # A failed run is kept visible and is not silently repeated.
                meta["vaihe"] = meta.get("vaihe") or "epäonnistui"
            (folder / "meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
            print(time.strftime("%H:%M:%S"), folder.name, meta.get("vaihe"), f"{meta.get('kulu_usd', 0):.4f} $", meta.get("kutsut"), "calls", flush=True)
    return 0


def cmd_import(a):
    """Imports a C run made outside the bench into the same form. The run is marked as imported, and it is not regarded as a measurement of the locked series."""
    d = load()
    q = {x["id"]: x for x in d["kysymykset"]}.get(a.question) or sys.exit(f"Unknown question {a.question}")
    profile = Path(a.profile)
    run_log = Path(a.run_log).read_text(encoding="utf-8") if a.run_log else ""
    target = RUNS / a.run_id
    target.mkdir(parents=True, exist_ok=True)
    setup = target / "asetelma.json"
    if not setup.exists():
        setup.write_text(json.dumps({"tunnus": a.run_id, "palvelu": a.service, "malli": a.model, "kysymyssarja": digest(), "lukittu": False, "tuotu": a.description}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    folder = target / f"C-{q['id']}-{a.repeat}"
    if (folder / "meta.json").exists():
        print("already exists:", folder.name); return 1
    folder.mkdir(exist_ok=True)
    for name in ("raportti.md", "kirjasto.json"):
        if (profile / name).exists(): shutil.copy2(profile / name, folder / name)
    if (profile / "library.sqlite").exists():
        (folder / "aineisto.json").write_text(json.dumps(extract_material(profile / "library.sqlite"), ensure_ascii=False, indent=1), encoding="utf-8")
    if run_log: (folder / "ajo.log").write_text(run_log, encoding="utf-8")
    ending = re.search(r"^\[(\d+) s\] (?:END|LOPPU) (\w+) · (?:cost|kulut) \[(\d+),(\d+)", run_log, re.M)
    meta = {"varsi": "C", "kysymys": q["id"], "toisto": a.repeat, "palvelu": a.service, "malli": a.model, "tuotu": a.description,
            "vaihe": ending.group(2) if ending else ("epäonnistui" if not (folder / "raportti.md").exists() else None),
            "kesto_s": int(ending.group(1)) if ending else None, "kutsut": int(ending.group(3)) if ending else None,
            "kulu_usd": int(ending.group(4)) / 1e6 if ending else None, "sovellus_sha256": None}
    (folder / "meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(folder.name, meta["vaihe"], meta["kesto_s"], "s", meta["kutsut"], "calls")
    return 0


# ---------- preparation ----------

def body_text(md):
    """The actual text of the report without the list of sources, the method section and the code blocks."""
    md = re.sub(r"```.*?```", "", md, flags=re.S)
    rows = md.splitlines()
    ending = next((i for i, l in enumerate(rows) if re.match(r"^#+ .*(Lähd|Lähte|Viitte|Kirjallisuus|Sources|References|Miten tutkimus tehtiin)", l)), len(rows))
    return "\n".join(l for l in rows[:ending] if not l.startswith("|"))


def sentences(md):
    """All the sentences of the text and their reference numbers."""
    reference = re.compile(r"\[(\d+(?:\s*[,–-]\s*\d+)*)\]")
    out = []
    for paragraph in re.split(r"\n\s*\n|\n(?=\s*[-*] )|\n(?=#)", body_text(md)):
        if paragraph.lstrip().startswith("#"): continue
        paragraph = " ".join(paragraph.split())
        for s in re.split(r"(?<=[.!?])\s+(?=[A-ZÄÖÅ\-])", paragraph):
            nums = []
            for m in reference.finditer(s):
                for piece in re.split(r"\s*,\s*", m.group(1)):
                    v = re.split(r"\s*[–-]\s*", piece)
                    nums += list(range(int(v[0]), int(v[-1]) + 1))
            if len(s) > 40:
                out.append({"lause": s, "viitteet": sorted(set(nums))})
    return out


def claim_sample(md, seed, size, run_id):
    cited = [s for s in sentences(md) if s["viitteet"]]
    rnd = random.Random(f"{seed}:{run_id}")
    chosen = sorted(rnd.sample(range(len(cited)), min(size, len(cited))))
    return {"viitattuja_lauseita": len(cited), "otos": [dict(nro=i + 1, **cited[i]) for i in chosen]}


def identifiers(text):
    """All the publication identifiers found in the texts in a comparable form."""
    t = text or ""
    out = {"doi:" + m.group(1).rstrip(".").lower() for m in re.finditer(r"\b(10\.\d{4,9}/[^\s,;\"'<>\]]+)", t)}
    out |= {"arxiv:" + m.group(1) for m in re.finditer(r"(?:arxiv\.org/(?:abs|pdf|html)/|arXiv:\s*)(\d{4}\.\d{4,5})", t, re.I)}
    out |= {"pmid:" + m.group(1) for m in re.finditer(r"pubmed\.ncbi\.nlm\.nih\.gov/(\d+)", t)}
    out |= {"nct:" + m.group(1) for m in re.finditer(r"\b(NCT\d{8})\b", t)}
    return out


def address(u):
    return re.sub(r"^https?://(www\.)?", "", (u or "").lower()).rstrip("/")


def matches(p, text, title=None):
    """Is the key work this identifier, address or title."""
    kind, value = p["tunniste"].split(":", 1)
    if kind == "url":
        return address(value) in address(text) or (title is not None and title_matches(p, title))
    identifier = f"{kind}:{value.lower() if kind == 'doi' else value}"
    return identifier in identifiers(text) or (title is not None and title_matches(p, title))


def title_matches(p, title):
    """A title corresponds to a key work only if an exact title has been recorded for the key work."""
    return bool(p.get("otsikko")) and _same(p["otsikko"], title)


def _same(a, b):
    import difflib
    n = lambda s: " ".join(re.sub(r"[^a-z0-9 ]+", " ", (s or "").lower()).split())
    return bool(n(a)) and difflib.SequenceMatcher(None, n(a), n(b)).ratio() >= 0.9


def funnel(q, material, source_list):
    """For each key work: how far it got from the search results towards the report."""
    a = material or {}
    doi_by_url = {x["url"]: x["doi"] for x in a.get("doit", [])}
    everything = lambda x: " ".join(filter(None, [x.get("url"), doi_by_url.get(x.get("url"), ""), x.get("doi") or ""]))
    out = {}
    for p in q["perusteokset"]:
        matching = {x["url"] for x in a.get("osumat", []) if matches(p, everything(x), x.get("otsikko"))}
        was_found = bool(matching)
        # Screening, queue and reading are also recognised from the address because they do not always have a title (e.g. a failed PDF).
        is_same = lambda x: x.get("url") in matching or matches(p, everything(x), x.get("otsikko"))
        screened = any(is_same(x) for x in a.get("karsitut", []))
        side_issue = any(is_same(x) for x in a.get("sivuseikat", []))
        read_pages = [x for x in a.get("sivut", []) if x.get("tila") == "read" and is_same(x)]
        was_read = bool(read_pages)
        read_failed = not was_read and any(x.get("tila") != "read" and is_same(x) for x in a.get("sivut", []))
        urls = {x["url"] for x in read_pages}
        note_count = sum(1 for m in a.get("muistiinpanot", []) if m.get("lahde") in urls)
        in_report = any(matches(p, r.get("viite", "") + " " + (r.get("doi") or "") + " " + (r.get("osoite") or ""), r.get("rekisterin_otsikko")) for r in source_list)
        out[p["id"]] = {"loytyi": was_found or was_read or read_failed, "karsittu": screened, "sivuseikka": side_issue, "luku_epaonnistui": read_failed,
                        "luettu": was_read, "muistiinpanoja": note_count, "raportissa": in_report}
    return out


def stage(s):
    """The last stage that the key work reached."""
    if s["raportissa"]: return "in the report"
    if s["muistiinpanoja"]: return "in the notes"
    if s["luettu"]: return "read"
    if s.get("luku_epaonnistui"): return "read failed"
    if s["karsittu"]: return "screened out"
    if s["sivuseikka"]: return "side issue"
    if s["loytyi"]: return "found"
    return "not found"


def source_stats(source_list):
    years = [r["rekisterin_vuosi"] for r in source_list if isinstance(r.get("rekisterin_vuosi"), int)]
    was_found = [r for r in source_list if r.get("tila") == 200 and (r.get("samankaltaisuus") is None or r["samankaltaisuus"] >= 0.5)]
    ei = [r for r in source_list if r.get("tila") in (404, 410)]
    return {"lahteita": len(source_list), "loytyi": len(was_found), "ei_loytynyt": len(ei),
            "vuosimediaani": statistics.median(years) if years else None,
            "vanhoja_2023_tai_aiemmin": sum(1 for y in years if y <= 2023), "vuosi_tiedossa": len(years)}


def blind_text(md):
    """Removes the parts that identify the system: the method section, the footer and the name."""
    sections = re.split(r"\n## (?:Miten tutkimus tehtiin|How the research was done)\n", md)
    text = sections[0]
    if len(sections) > 1:
        remainder = re.split(r"\n## (Lähdeluettelo|Sources)\n", sections[1])
        if len(remainder) > 2: text += f"\n\n## {remainder[1]}\n" + remainder[2].split("\n---")[0]
    text = re.sub(r"\nTutkimusraportti · tavoite \d+ · versio \d+\n", "\n", text)
    text = re.sub(r"\n\*Raportin on kirjoittanut tekoäly[^\n]*\*\n", "\n", text)
    text = re.sub(r"\bHexell(in|iä|ille|issä)?\b", "Järjestelmä", text)
    return text


def run_folders(run_id):
    target = RUNS / run_id
    if not target.is_dir(): raise SystemExit(f"No runs with the identifier {run_id}")
    return sorted(p for p in target.iterdir() if p.is_dir() and (p / "meta.json").exists())


def cmd_prepare(a):
    import sources
    d = load(); questions = {q["id"]: q for q in d["kysymykset"]}
    target = RUNS / a.run_id
    cache_path = target / "lahdemuisti.json"
    cache = json.loads(cache_path.read_text(encoding="utf-8")) if cache_path.exists() else {}
    blind = target / "sokko"; blind.mkdir(exist_ok=True)
    blind_key_path = target / "sokko-avain.json"
    blind_key = json.loads(blind_key_path.read_text(encoding="utf-8")) if blind_key_path.exists() else {}
    rnd = random.Random(f"{d['arviointi']['siemen']}:{a.run_id}:sokko")
    for folder in run_folders(a.run_id):
        meta = json.loads((folder / "meta.json").read_text(encoding="utf-8"))
        q = questions[meta["kysymys"]]
        if not (folder / "raportti.md").exists():
            print("no report:", folder.name); continue
        md = (folder / "raportti.md").read_text(encoding="utf-8")
        checked_sources = []
        for reference in sources.refs(md):
            # A failed check is done again because the reason may be temporary or in the checker.
            if reference not in cache or cache[reference].get("tila") != 200:
                cache[reference] = sources.check(reference)
                cache_path.write_text(json.dumps(cache, ensure_ascii=False, indent=1), encoding="utf-8")
            checked_sources.append(cache[reference])
        (folder / "lahteet.json").write_text(json.dumps(checked_sources, ensure_ascii=False, indent=1), encoding="utf-8")
        material = json.loads((folder / "aineisto.json").read_text(encoding="utf-8")) if (folder / "aineisto.json").exists() else None
        everything = sentences(md)
        stats = {**source_stats(checked_sources), "lauseita": len(everything), "viittaamattomia": sum(1 for s in everything if not s["viitteet"])}
        if material:
            stats |= {"osumia": len({x["url"] for x in material["osumat"]}), "luettuja": sum(1 for x in material["sivut"] if x["tila"] == "read"),
                        "karsittuja": len(material["karsitut"]), "muistiinpanoja": len(material["muistiinpanot"])}
        s = funnel(q, material, checked_sources)
        (folder / "valmistelu.json").write_text(json.dumps({"tilasto": stats, "suppilo": s}, ensure_ascii=False, indent=1), encoding="utf-8")
        template = folder / "arvio.json"
        if not template.exists():
            o = claim_sample(md, d["arviointi"]["siemen"], d["arviointi"]["otos"], folder.name)
            template.write_text(json.dumps({"viitattuja_lauseita": o["viitattuja_lauseita"],
                                         "tuki": [{**x, "arvio": None, "perustelu": ""} for x in o["otos"]]}, ensure_ascii=False, indent=1), encoding="utf-8")
        if folder.name not in blind_key.values():
            while True:
                run_id = f"vastaus-{rnd.randrange(1000, 10000)}"
                if run_id not in blind_key: break
            blind_key[run_id] = folder.name
            (blind / f"{run_id}.md").write_text(f"Kysymys: {q['kysymys']}\n\n" + blind_text(md), encoding="utf-8")
        print(folder.name, json.dumps(stats, ensure_ascii=False), {k: stage(v) for k, v in s.items()})
    blind_key_path.write_text(json.dumps(blind_key, ensure_ascii=False, indent=1), encoding="utf-8")
    gradings = target / "sokko-arviot.json"
    if not gradings.exists():
        gradings.write_text(json.dumps({t: {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None} for t in sorted(blind_key)}, ensure_ascii=False, indent=1), encoding="utf-8")
    else:
        previous_ones = json.loads(gradings.read_text(encoding="utf-8"))
        for t in blind_key:
            previous_ones.setdefault(t, {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None})
        gradings.write_text(json.dumps(previous_ones, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0


# ---------- assessment aid ----------

def words(s):
    """Search words: numbers (a decimal comma into a point) weigh three times, other words of at least four characters once."""
    t = (s or "").lower()
    numbers = {m.replace(",", ".") for m in re.findall(r"\d+(?:[.,]\d+)?", t) if len(m) > 1 or "." in m or "," in m}
    other_words = {w for w in re.findall(r"[a-zäöå][a-zäöå0-9-]{3,}", t)}
    return {**{w: 1 for w in other_words}, **{l: 3 for l in numbers}}


def best_passages(text, search_words, n=2, size=450):
    """The passages of the source text that have the most of the same search words."""
    sentence_list = re.split(r"(?<=[.!?])\s+", " ".join((text or "").split()))
    windows, current = [], ""
    for l in sentence_list:
        current = (current + " " + l).strip()
        if len(current) >= size:
            windows.append(current); current = l
    if current: windows.append(current)
    scored = []
    for i, w in enumerate(windows):
        own = words(w)
        p = sum(v for k, v in search_words.items() if k in own)
        if p: scored.append((p, i, w))
    return [(p, w) for p, i, w in sorted(scored, key=lambda x: (-x[0], x[1]))[:n]]


def source_text(reference):
    """The text of the source for the evaluator. The cache is in a temporary folder, not in the repository."""
    import source_text
    folder = Path(tempfile.gettempdir()) / "hexell-bench" / "texts"
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / (hashlib.sha1(reference.encode("utf-8")).hexdigest() + ".txt")
    if not path.exists():
        path.write_text(source_text.source_text(reference)[0], encoding="utf-8")
    return path.read_text(encoding="utf-8")


def cmd_passages(a):
    import sources
    for folder in run_folders(a.run_id):
        if a.folder and folder.name != a.folder: continue
        if not (folder / "arvio.json").exists(): continue
        md = (folder / "raportti.md").read_text(encoding="utf-8")
        references = sources.refs(md)
        grading = json.loads((folder / "arvio.json").read_text(encoding="utf-8"))
        material = json.loads((folder / "aineisto.json").read_text(encoding="utf-8")) if (folder / "aineisto.json").exists() else {}
        print(f"\n######## {folder.name}")
        for x in grading["tuki"]:
            print(f"\n== {x['nro']} {x['viitteet']} {'[' + x['arvio'] + ']' if x.get('arvio') else ''}\n{x['lause']}")
            for n in x["viitteet"]:
                if n > len(references):
                    print(f"  [{n}] THE REFERENCE IS MISSING FROM THE LIST"); continue
                reference = references[n - 1]
                search_words = words(x["lause"])
                # The quote of Hexell's note from the same source brings the English search words.
                quotes = [m for m in material.get("muistiinpanot", []) if m.get("lainaus") and m.get("lahde") and address_in_reference(m["lahde"], reference)]
                source_txt = source_text(reference)
                print(f"  [{n}] {reference[:160]} · {len(source_txt)} characters")
                if quotes:
                    closest = max(quotes, key=lambda m: sum(v for k, v in search_words.items() if k in words(m["vaite"])))
                    search_words = {**search_words, **words(closest["lainaus"])}
                    # The quote is Hexell's own note. It is valid for the assessment only if it is found in the text of the source.
                    in_text = quote_in_source(closest["lainaus"], source_txt)
                    print(f"     Hexell's closest note ({ {True: 'the quote is found in the source', False: 'THE QUOTE IS NOT FOUND in the source', None: 'the full text was not received, the quote cannot be checked'}[in_text] }): {closest['vaite'][:300]} | \"{closest['lainaus'][:400]}\"")
                for p, w in best_passages(source_txt, search_words, n=a.passages):
                    print(f"     ({p}) {w[:700]}")
    return 0


def quote_in_source(quote, text):
    """Is the quote found in the text of the source regardless of punctuation and letter case. None if there is no text."""
    if len(text or "") < 500: return None
    # PDF text may lose its spaces, so only letters and digits are compared.
    n = lambda s: re.sub(r"[^a-z0-9äöå]+", "", s.lower())
    # Reference numbers ([ 15 ], [3, 4]) are missing from some of the text sources, so they are left out of the comparison.
    without_refs = lambda s: re.sub(r"\[\s*\d+(?:\s*[,–-]\s*\d+)*\s*\]", " ", s)
    l, t = n(without_refs(quote)), n(without_refs(text))
    if l in t or (len(l) > 100 and l[:50] in t and l[-50:] in t): return True
    # A quote missing from a mere abstract does not show anything: Hexell may have read the whole page.
    return False if "FULL TEXT:" in text or "PAGE:" in text else None


def address_in_reference(url, reference):
    return address(url)[:60] in address(reference) or any(t in identifiers(reference) for t in identifiers(url))


# ---------- summary ----------

def bootstrap(values, seed, rounds=2000):
    """The mean and the 95 % percentile interval by resampling the questions."""
    if not values: return None, None, None
    rnd = random.Random(seed)
    mean = statistics.fmean(values)
    if len(values) == 1: return mean, None, None
    resamples = sorted(statistics.fmean(rnd.choices(values, k=len(values))) for _ in range(rounds))
    return mean, resamples[int(0.025 * rounds)], resamples[int(0.975 * rounds) - 1]


def collect(run_ids, d):
    questions = {q["id"]: q for q in d["kysymykset"]}
    rows = []
    for run_id in run_ids:
        target = RUNS / run_id
        blind_key = json.loads((target / "sokko-avain.json").read_text(encoding="utf-8")) if (target / "sokko-avain.json").exists() else {}
        gradings = json.loads((target / "sokko-arviot.json").read_text(encoding="utf-8")) if (target / "sokko-arviot.json").exists() else {}
        back = {v: k for k, v in blind_key.items()}
        setup = json.loads((target / "asetelma.json").read_text(encoding="utf-8"))
        for folder in run_folders(run_id):
            meta = json.loads((folder / "meta.json").read_text(encoding="utf-8"))
            q = questions[meta["kysymys"]]
            prepared = json.loads((folder / "valmistelu.json").read_text(encoding="utf-8")) if (folder / "valmistelu.json").exists() else None
            grading = json.loads((folder / "arvio.json").read_text(encoding="utf-8")) if (folder / "arvio.json").exists() else None
            blind = gradings.get(back.get(folder.name), {})
            rows.append({"tunnus": run_id, "malli": setup["malli"], "kansio": folder.name, "meta": meta, "q": q, "val": prepared, "arvio": grading, "sokko": blind})
    return rows


def score(r):
    k = (r["sokko"] or {}).get("kattavuus") or {}
    if not k or any(v is None for v in k.values()): return None
    return sum(k.values()) / len(k)


def support(r):
    t = (r["arvio"] or {}).get("tuki") or []
    if not t or any(x["arvio"] not in SUPPORT for x in t): return None
    m = {l: sum(1 for x in t if x["arvio"] == l) for l in SUPPORT}
    return m | {"n": len(t) - m["ei tarkistettavissa"]} if len(t) > m["ei tarkistettavissa"] else None


def per_question(rows, f):
    """The mean of the repeats per question, so that the repeats do not inflate the sample."""
    by = {}
    for r in rows:
        v = f(r)
        if v is not None: by.setdefault(r["q"]["id"], []).append(v)
    return {k: statistics.fmean(v) for k, v in by.items()}


def show(mean, low, high, percent=True, decimals=0):
    if mean is None: return "–"
    f = (lambda x: f"{100 * x:.{decimals}f} %") if percent else (lambda x: f"{x:.{decimals}f}")
    return f(mean) + (f" ({f(low)}–{f(high)})" if low is not None else "")


def cmd_summary(a):
    d = load(); seed = d["arviointi"]["siemen"]
    rows = collect(a.run_ids, d)
    out = [f"# Results of the benchmark bench", "", f"Runs: {', '.join(a.run_ids)} · question series {digest()[:16]} · {'locked' if lock_ok() else 'NOT LOCKED (draft)'}",
           f"In parentheses the 95 % confidence interval from resampling the questions (bootstrap, seed {seed}). Repeats are averaged per question.", ""]
    model = sorted({r["malli"] for r in rows})
    out += [f"Model: {', '.join(model)}", ""]
    for subset in ("kehitys", "testi"):
        js = [r for r in rows if r["q"]["joukko"] == subset]
        if not js: continue
        out += ["## " + {"kehitys": "Development", "testi": "Test"}[subset] + " set", "", "| Metric | " + " | ".join(v for v in ARMS if any(r["meta"]["varsi"] == v for r in js)) + " |",
                "|---|" + "---|" * len([v for v in ARMS if any(r["meta"]["varsi"] == v for r in js)])]
        arms = [v for v in ARMS if any(r["meta"]["varsi"] == v for r in js)]
        def row(name, f, **kw):
            cells = []
            for v in arms:
                pk = per_question([r for r in js if r["meta"]["varsi"] == v], f)
                cells.append(show(*bootstrap(list(pk.values()), seed), **kw) + (f" · n={len(pk)}" if pk else ""))
            out.append(f"| {name} | " + " | ".join(cells) + " |")
        row("Coverage", score)
        row("Sampled claim gets full support", lambda r: (lambda t: t and t["tukee"] / t["n"])(support(r)))
        row("Sampled claim not supported or source missing", lambda r: (lambda t: t and (t["ei tue"] + t["puuttuu"]) / t["n"])(support(r)))
        row("Sampled claims that could not be checked", lambda r: (lambda t: t and t["ei tarkistettavissa"])(support(r)), percent=False, decimals=1)
        row("Source found in a registry", lambda r: r["val"] and r["val"]["tilasto"]["lahteita"] and r["val"]["tilasto"]["loytyi"] / r["val"]["tilasto"]["lahteita"])
        row("Sources", lambda r: r["val"] and r["val"]["tilasto"]["lahteita"], percent=False)
        # Errors are counted only from assessed reports: an empty template does not mean zero errors.
        is_graded = lambda r: bool(r["sokko"]) and all(v is not None for v in r["sokko"].get("kattavuus", {"k1": None}).values())
        row("Serious errors in the report", lambda r: sum(1 for x in r["sokko"].get("virheet", []) if x.get("vakava")) if is_graded(r) else None, percent=False, decimals=1)
        row("Minor errors in the report", lambda r: sum(1 for x in r["sokko"].get("virheet", []) if not x.get("vakava")) if is_graded(r) else None, percent=False, decimals=1)
        row("Key work in the report", lambda r: r["val"] and r["q"]["perusteokset"] and statistics.fmean(1.0 if s["raportissa"] else 0.0 for s in r["val"]["suppilo"].values()))
        row("Cost $", lambda r: r["meta"].get("kulu_usd"), percent=False, decimals=3)
        row("Duration min", lambda r: r["meta"].get("kesto_s") and r["meta"]["kesto_s"] / 60, percent=False)
        row("Completed", lambda r: 1.0 if r["meta"].get("vaihe") in ("completed", "valmis") else 0.0)
        out.append("")
        for v in arms:
            vv = [r for r in js if r["meta"]["varsi"] == v]
            assumption = [r["sokko"].get("oletus") for r in vv if r["q"]["tyyppi"] == "väärä oletus" and r["sokko"].get("oletus")]
            lack = [r["sokko"]["kattavuus"].get("k1") for r in vv if r["q"]["tyyppi"] == "näytön puute" and r["sokko"].get("kattavuus", {}).get("k1") is not None]
            if assumption or lack:
                out.append(f"- {v}: false assumption corrected {', '.join(assumption) or '–'}; lack of evidence acknowledged (k1) {', '.join(str(x) for x in lack) or '–'}")
        if any(r["meta"]["varsi"] == "C" for r in js) and any(r["meta"]["varsi"] != "C" for r in js):
            out += ["", "Paired difference in coverage (C minus the baseline, the same questions):", ""]
            c = per_question([r for r in js if r["meta"]["varsi"] == "C"], score)
            for v in [x for x in arms if x != "C"]:
                o = per_question([r for r in js if r["meta"]["varsi"] == v], score)
                differences = [c[k] - o[k] for k in c if k in o]
                mean, low, high = bootstrap(differences, seed)
                out.append(f"- C − {v}: {show(mean, low, high, decimals=1)} · {len(differences)} questions")
        out.append("")
    # Where information is lost: a key point that was not covered, and the last stage of its key work.
    lost_at = {}
    for r in rows:
        if r["meta"]["varsi"] == "A" or not r["val"]: continue
        k = (r["sokko"] or {}).get("kattavuus") or {}
        for kk in r["q"]["keskeiset"]:
            value = k.get(kk["id"])
            if value is None or value >= 1: continue
            if not kk["perusteokset"]:
                cause = "no key work"
            else:
                stages = [stage(r["val"]["suppilo"][p]) for p in kk["perusteokset"]]
                stage_order = ["in the report", "in the notes", "read", "read failed", "screened out", "side issue", "found", "not found"]
                furthest = min(stages, key=stage_order.index)
                cause = {"in the report": "writing (source in the report, point missing)", "in the notes": "writing", "read": "reading (no notes)", "read failed": "reading (read failed)",
                       "screened out": "screening", "side issue": "reading queue (side issue)", "found": "reading queue", "not found": "search"}[furthest]
            lost_at.setdefault(r["meta"]["varsi"], {}).setdefault(cause, 0)
            lost_at[r["meta"]["varsi"]][cause] += 1 - value
    if lost_at:
        out += ["## Where the missing key points were lost", "", "Scores of the missing points divided according to the stage that the key work of the point last reached.", ""]
        for v, causes in sorted(lost_at.items()):
            total = sum(causes.values())
            out.append(f"- {v}: " + "; ".join(f"{s} {p:.1f} ({100 * p / total:.0f} %)" for s, p in sorted(causes.items(), key=lambda x: -x[1])))
        out.append("")
    stages = {}
    for r in rows:
        if r["meta"]["varsi"] == "A" or not r["val"]: continue
        for s in r["val"]["suppilo"].values():
            stages.setdefault(r["meta"]["varsi"], {}).setdefault(stage(s), 0)
            stages[r["meta"]["varsi"]][stage(s)] += 1
    if stages:
        out += ["## Funnel of the key works", "", "How far each key work named in advance got.", ""]
        for v, x in sorted(stages.items()):
            out.append(f"- {v}: " + ", ".join(f"{k} {n}" for k, n in sorted(x.items(), key=lambda y: -y[1])))
        out.append("")
    missing = [r["kansio"] for r in rows if score(r) is None or support(r) is None]
    if missing:
        out += [f"Not assessed or unfinished: {', '.join(missing)}", ""]
    text = "\n".join(out)
    if a.out_file: Path(a.out_file).write_text(text + "\n", encoding="utf-8")
    print(text)
    return 0


def main(argv=None):
    p = argparse.ArgumentParser(description="The benchmark bench of Hexell Research")
    s = p.add_subparsers(dest="command", required=True)
    t = s.add_parser("check"); t.add_argument("--online", action="store_true"); t.add_argument("--record-titles", action="store_true")
    s.add_parser("lock")
    r = s.add_parser("run")
    r.add_argument("--arm", choices=ARMS, required=True)
    r.add_argument("--subset", choices=("development", "test", "all"), default="development")
    r.add_argument("--questions", help="identifiers separated by commas; overrides the set")
    r.add_argument("--repeats", type=int, default=1)
    r.add_argument("--service", default="openrouter", choices=("openrouter", "deepseek"))
    r.add_argument("--model", required=True)
    r.add_argument("--run-id", required=True)
    r.add_argument("--allow-paid", action="store_true", help="the user has approved the paid run")
    r.add_argument("--draft", action="store_true", help="allow an unlocked question series for a trial")
    r.add_argument("--reserve", type=int, default=0, help="C: start only if at least this many requests of the free model's daily quota are left (return code 3 = wait for the reset)")
    v = s.add_parser("prepare"); v.add_argument("run_id")
    kv = s.add_parser("dry"); kv.add_argument("--question", default="dvit"); kv.add_argument("--service", default="openrouter"); kv.add_argument("--model", required=True)
    i = s.add_parser("import"); i.add_argument("--profile", required=True); i.add_argument("--run-log"); i.add_argument("--question", required=True)
    i.add_argument("--repeat", type=int, default=1); i.add_argument("--service", required=True); i.add_argument("--model", required=True)
    i.add_argument("--run-id", required=True); i.add_argument("--description", required=True)
    k = s.add_parser("passages"); k.add_argument("run_id"); k.add_argument("--folder"); k.add_argument("--passages", type=int, default=2)
    y = s.add_parser("summary"); y.add_argument("run_ids", nargs="+"); y.add_argument("--out-file")
    a = p.parse_args(argv)
    return {"check": cmd_check, "lock": cmd_lock, "run": cmd_run, "prepare": cmd_prepare, "passages": cmd_passages, "import": cmd_import, "dry": cmd_dry, "summary": cmd_summary}[a.command](a)


if __name__ == "__main__":
    sys.exit(main())
