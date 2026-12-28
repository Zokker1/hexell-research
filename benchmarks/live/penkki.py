"""The benchmark bench of Hexell Research (docs/EVALUATION.md, decision D51).

Commands (the names are Finnish because the saved runs use them):
  tarkista [--verkko]   check: the structure of the question series; --verkko (network) looks up the identifiers of the key works in registries
  lukitse               lock: records the hash of the question series after the user's approval
  aja                   run: runs arm A, B or C for the chosen questions (a paid model requires --salli-maksu, allow payment)
  valmistele TUNNUS     prepare: check of the sources, samples, funnel, blind reports and assessment templates
  yhteenveto TUNNUS...  summary: calculates the result table from the assessed runs

The key points and key works are only the evaluator's material. They are never sent to the arms.
"""
import argparse, hashlib, html, json, os, random, re, shutil, sqlite3, statistics, subprocess, sys, tempfile, time
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
KYSYMYKSET = HERE / "kysymykset.json"
LUKKO = HERE / "lukko.json"
AJOT = HERE / "ajot"
sys.path.insert(0, str(HERE))
VARRET = ("A", "B", "C")
ALAT = {"lääketiede", "tekoäly", "ympäristö", "talous"}
TYYPIT = {"vaikutus", "tilannekatsaus", "vertailu", "väärä oletus", "näytön puute"}
# "ei tarkistettavissa" (cannot be checked): the evaluator did not get the text of the source. Such claims are left out of the denominator of the shares and shown separately.
TUKI = ("tukee", "osittain", "ei tue", "puuttuu", "ei tarkistettavissa")
TUNNISTE = re.compile(r"^(doi:10\.\d{4,9}/\S+|arxiv:\d{4}\.\d{4,5}|pmid:\d+|nct:NCT\d{8}|url:https?://\S+)$")


def lataa(polku=None):
    return json.loads(Path(polku or KYSYMYKSET).read_text(encoding="utf-8"))


def tiiviste(polku=None):
    return hashlib.sha256(Path(polku or KYSYMYKSET).read_bytes()).hexdigest()


# ---------- question series ----------

def tarkista_rakenne(d):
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
        if q.get("ala") not in ALAT: v.append(f"{n}: field")
        if q.get("tyyppi") not in TYYPIT: v.append(f"{n}: type")
        if not isinstance(q.get("tuore"), bool): v.append(f"{n}: recent")
        if not str(q.get("kysymys", "")).strip().endswith("?"): v.append(f"{n}: question")
        if q.get("tyyppi") == "väärä oletus" and not q.get("oletus"): v.append(f"{n}: the assumption is missing")
        ps = {p.get("id") for p in q.get("perusteokset", [])}
        if len(ps) != len(q.get("perusteokset", [])): v.append(f"{n}: the identifiers of the key works are repeated")
        for p in q.get("perusteokset", []):
            if not TUNNISTE.match(str(p.get("tunniste", ""))): v.append(f"{n}/{p.get('id')}: identifier {p.get('tunniste')}")
            if not p.get("nimi"): v.append(f"{n}/{p.get('id')}: name")
        ks = q.get("keskeiset", [])
        if [k.get("id") for k in ks] != [f"k{i}" for i in range(1, 7)]: v.append(f"{n}: there must be six key points (k1–k6)")
        for k in ks:
            if not k.get("teksti"): v.append(f"{n}/{k.get('id')}: text")
            for r in k.get("perusteokset", []):
                if r not in ps: v.append(f"{n}/{k.get('id')}: unknown key work {r}")
    for joukko in ("kehitys", "testi"):
        js = [q for q in qs if q.get("joukko") == joukko]
        if len(js) != 8: v.append(f"{joukko}: {len(js)} questions, there must be 8")
        if {q.get("ala") for q in js} != ALAT: v.append(f"{joukko}: not all fields are included")
        for t in ("väärä oletus", "näytön puute"):
            if not any(q.get("tyyppi") == t for q in js): v.append(f"{joukko}: no question of type {t}")
        if not any(q.get("tuore") for q in js): v.append(f"{joukko}: no recent question")
    return v


def viitteeksi(p):
    """The identifier of a key work into the form understood by the source checker."""
    laji, arvo = p["tunniste"].split(":", 1)
    return {"doi": f"{p['nimi']}. https://doi.org/{arvo}", "arxiv": f"{p['nimi']}. arXiv:{arvo}", "nct": f"{p['nimi']}. {arvo}",
            "pmid": f"{p['nimi']}. https://pubmed.ncbi.nlm.nih.gov/{arvo}/", "url": f"{p['nimi']}. {arvo}"}[laji]


def komento_tarkista(a):
    d = lataa()
    virheet = tarkista_rakenne(d)
    for x in virheet:
        print("ERROR", x)
    lukko = json.loads(LUKKO.read_text(encoding="utf-8")) if LUKKO.exists() else None
    print(f"{len(d['kysymykset'])} questions · state {d.get('tila')} · hash {tiiviste()[:16]} · lock {'matches' if lukko and lukko['sha256'] == tiiviste() else 'is missing or does not match'}")
    if a.verkko:
        import lahteet
        for q in d["kysymykset"]:
            for p in q["perusteokset"]:
                r = lahteet.check(viitteeksi(p))
                ok = r.get("tila") == 200
                kasin = not ok and bool(p.get("tarkistus"))
                virheet += [] if ok or kasin else [f"{q['id']}/{p['id']}: {p['tunniste']} state {r.get('tila')}"]
                print(f"{'OK ' if ok else 'BY HAND' if kasin else 'NO '} {q['id']}/{p['id']} {r.get('tila')} {r.get('rekisteri')} {r.get('rekisterin_vuosi')} | {(r.get('rekisterin_otsikko') or '')[:110]}")
                if ok and a.kirjaa_otsikot and r.get("rekisterin_otsikko"):
                    p["otsikko"] = html.unescape(re.sub(r"\s+[-|]\s+[^-|]*$", "", r["rekisterin_otsikko"]) if r.get("rekisteri") == "sivu" else r["rekisterin_otsikko"]).rstrip("*").strip()
        if a.kirjaa_otsikot:
            if d.get("tila") != "luonnos":
                print("Titles are recorded only in a draft."); return 1
            KYSYMYKSET.write_text(json.dumps(d, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    return 1 if virheet else 0


def komento_lukitse(a):
    d = lataa()
    if tarkista_rakenne(d):
        print("The series has errors, not locked."); return 1
    if d.get("tila") != "hyväksytty":
        print("The user's approval is missing: the state must be 'hyväksytty' (approved) before locking."); return 1
    LUKKO.write_text(json.dumps({"sha256": tiiviste(), "lukittu": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                                 "kysymyksia": len(d["kysymykset"])}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print("Locked", tiiviste()); return 0


def lukko_kunnossa():
    return LUKKO.exists() and json.loads(LUKKO.read_text(encoding="utf-8"))["sha256"] == tiiviste()


# ---------- runs ----------

def ilmainen(palvelu, malli):
    return palvelu == "openrouter" and re.fullmatch(r"[^:/\s]+/[^:/\s]+:free", malli) is not None


def valitse(d, joukko, nimet):
    qs = d["kysymykset"]
    if nimet:
        tunnetut = {q["id"]: q for q in qs}
        puuttuu = [n for n in nimet if n not in tunnetut]
        if puuttuu: raise SystemExit("Unknown questions: " + ", ".join(puuttuu))
        return [tunnetut[n] for n in nimet]
    return [q for q in qs if joukko == "kaikki" or q["joukko"] == joukko]


def sovellus():
    # Only the development build: the release build ignores HEXEL_TEST_HOME and would open the user's own profile.
    p = ROOT / "target/debug/hexel-research.exe"
    if p.exists(): return p
    raise SystemExit("target/debug/hexel-research.exe is missing: cargo build --locked -p hexel-research --features custom-protocol")


def penkkiohjelma():
    for p in (ROOT / "target/release/hexell-penkki.exe", ROOT / "target/debug/hexell-penkki.exe"):
        if p.exists(): return p
    raise SystemExit("hexell-penkki.exe is missing: cargo build --locked -p hexel-bench")


def poimi_aineisto(tietokanta):
    """The information needed for the funnel from the test profile's library. The database is the bench's own test profile."""
    c = sqlite3.connect(f"file:{Path(tietokanta).as_posix()}?mode=ro", uri=True)
    rivit = lambda laji: [(k, json.loads(v)) for k, v in c.execute("select key, value from library where kind=?", (laji,))]
    out = {
        "osumat": [{"url": k, "otsikko": v} for k, v in rivit("named")],
        "doit": [{"url": k, "doi": v} for k, v in rivit("doi")],
        "karsitut": [{"url": k, "otsikko": v.get("title"), "syy": v.get("reason")} for k, v in rivit("skip")],
        "sivuseikat": [{"url": k, "otsikko": v.get("title")} for k, v in rivit("aside")],
        "sivut": [{"url": k, "tila": v.get("status"), "otsikko": v.get("title"), "doi": v.get("doi"), "muistiinpanoja": v.get("notes"), "syy": v.get("reason")} for k, v in rivit("page")],
        # The source of a note is a passage: address, paragraph and version of the page.
        "muistiinpanot": [{"lahde": (v.get("source") or {}).get("url") if isinstance(v.get("source"), dict) else v.get("source"),
                           "vaite": v.get("claim"), "lainaus": v.get("quote")} for _, v in rivit("note")],
        "haut": [{"haku": v.get("query"), "tila": v.get("status"), "osumia": v.get("hits"), "palvelu": v.get("engine")} for _, v in rivit("query")],
    }
    c.close()
    return out


def aja_c(q, kansio, palvelu, malli, profiili, vara=0):
    profiili.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "HEXEL_TEST_HOME": str(profiili)}
    env.pop("HEXEL_OFFLINE", None)
    if vara: env["HEXELL_VARA"] = str(vara)
    with open(kansio / "ajo.log", "w", encoding="utf-8") as log:
        r = subprocess.run(["node", str(HERE / "ajuri.mjs"), q["kysymys"], palvelu, malli, str(sovellus()), "aja"], env=env, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT)
    meta = json.loads((profiili / "ajuri.json").read_text(encoding="utf-8")) if (profiili / "ajuri.json").exists() else {}
    for nimi in ("raportti.md", "kirjasto.json"):
        if (profiili / nimi).exists(): shutil.copy2(profiili / nimi, kansio / nimi)
    if (profiili / "library.sqlite").exists():
        (kansio / "aineisto.json").write_text(json.dumps(poimi_aineisto(profiili / "library.sqlite"), ensure_ascii=False, indent=1), encoding="utf-8")
    kulut = meta.get("kulut") or [0, 0]
    return {"vaihe": meta.get("vaihe"), "syy": meta.get("syy"), "virhe": meta.get("virhe"), "kesto_s": meta.get("kesto_s"),
            "kutsut": kulut[0], "kulu_usd": kulut[1] / 1e6, "lupa": meta.get("lupa"), "asetukset": meta.get("asetukset"), "paluukoodi": r.returncode,
            "jaljella": meta.get("jaljella"), "kiintio": bool(meta.get("kiintio"))}


def komento_kuiva(a):
    """A dry run of arm C: the application starts, the settings and the consent text are checked, but no study is started and no model is called."""
    q = {x["id"]: x for x in lataa()["kysymykset"]}[a.kysymys]
    profiili = Path(tempfile.gettempdir()) / "hexell-penkki" / f"kuiva-{int(time.time())}"
    profiili.mkdir(parents=True)
    env = {**os.environ, "HEXEL_TEST_HOME": str(profiili)}
    env.pop("HEXEL_OFFLINE", None)
    r = subprocess.run(["node", str(HERE / "ajuri.mjs"), q["kysymys"], a.palvelu, a.malli, str(sovellus())], env=env, capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    meta = json.loads((profiili / "ajuri.json").read_text(encoding="utf-8")) if (profiili / "ajuri.json").exists() else {}
    print(r.stdout[-2000:])
    print(json.dumps({k: meta.get(k) for k in ("vaihe", "virhe", "asetukset", "lupa", "arvio")}, ensure_ascii=False, indent=1))
    shutil.rmtree(profiili, ignore_errors=True)
    return 0 if meta.get("vaihe") == "tarkistettu" else 1


def aja_ab(varsi, q, kansio, palvelu, malli, d):
    tehtava = kansio / "tehtava.json"
    tehtava.write_text(json.dumps({"kysymys": q["kysymys"], "kehote_A": d["kehote_A"]}, ensure_ascii=False), encoding="utf-8")
    env = {k: v for k, v in os.environ.items() if k != "HEXEL_OFFLINE"}
    with open(kansio / "ajo.log", "w", encoding="utf-8") as log:
        r = subprocess.run([str(penkkiohjelma()), varsi, palvelu, malli, str(tehtava), str(kansio)], env=env, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT)
    tehtava.unlink()
    meta = json.loads((kansio / "tulos.json").read_text(encoding="utf-8")) if (kansio / "tulos.json").exists() else {}
    return {**meta, "paluukoodi": r.returncode}


def komento_aja(a):
    d = lataa()
    if not lukko_kunnossa() and not a.luonnos:
        print("The question series has not been locked or it has changed after locking. A trial without locking: --luonnos (draft)."); return 1
    if not ilmainen(a.palvelu, a.malli) and not a.salli_maksu:
        print(f"{a.palvelu}/{a.malli} is not a free model. A paid run requires the user's permission and the option --salli-maksu (allow payment)."); return 2
    if not re.fullmatch(r"[a-z0-9-]+", a.tunnus):
        print("Identifier: lower-case letters, digits and a dash."); return 1
    kohde = AJOT / a.tunnus
    kohde.mkdir(parents=True, exist_ok=True)
    asetelma = {"tunnus": a.tunnus, "palvelu": a.palvelu, "malli": a.malli, "kysymyssarja": tiiviste(), "lukittu": lukko_kunnossa()}
    vanha = kohde / "asetelma.json"
    if vanha.exists() and {k: v for k, v in json.loads(vanha.read_text(encoding="utf-8")).items() if k != "lukittu"} != {k: v for k, v in asetelma.items() if k != "lukittu"}:
        print("The identifier already has runs with a different setup. Choose a new identifier."); return 1
    vanha.write_text(json.dumps(asetelma, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    profiilit = Path(tempfile.gettempdir()) / "hexell-penkki" / a.tunnus
    for q in valitse(d, a.joukko, a.kysymykset.split(",") if a.kysymykset else None):
        for n in range(1, a.toistot + 1):
            kansio = kohde / f"{a.varsi}-{q['id']}-{n}"
            if (kansio / "meta.json").exists():
                print("already finished:", kansio.name); continue
            kansio.mkdir(exist_ok=True)
            print(time.strftime("%H:%M:%S"), "starting", kansio.name, flush=True)
            alku = datetime.now(timezone.utc).isoformat(timespec="seconds")
            tulos = aja_c(q, kansio, a.palvelu, a.malli, profiilit / kansio.name, a.vara) if a.varsi == "C" else aja_ab(a.varsi, q, kansio, a.palvelu, a.malli, d)
            if tulos.get("kiintio"):
                # The study was not started and the model was not called: this is not a failed run, but it is run when the quota has been reset.
                shutil.rmtree(kansio, ignore_errors=True); shutil.rmtree(profiilit / kansio.name, ignore_errors=True)
                print(time.strftime("%H:%M:%S"), kansio.name, f"waiting: {tulos.get('jaljella')} of the daily quota left, {a.vara} needed", flush=True)
                return 3
            meta = {"varsi": a.varsi, "kysymys": q["id"], "toisto": n, "palvelu": a.palvelu, "malli": a.malli, "alku": alku,
                    "loppu": datetime.now(timezone.utc).isoformat(timespec="seconds"), "sovellus_sha256": hashlib.sha256(sovellus().read_bytes()).hexdigest(), **tulos}
            if not (kansio / "raportti.md").exists():
                # A failed run is kept visible and is not silently repeated.
                meta["vaihe"] = meta.get("vaihe") or "epäonnistui"
            (kansio / "meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
            print(time.strftime("%H:%M:%S"), kansio.name, meta.get("vaihe"), f"{meta.get('kulu_usd', 0):.4f} $", meta.get("kutsut"), "calls", flush=True)
    return 0


def komento_tuo(a):
    """Imports a C run made outside the bench into the same form. The run is marked as imported, and it is not regarded as a measurement of the locked series."""
    d = lataa()
    q = {x["id"]: x for x in d["kysymykset"]}.get(a.kysymys) or sys.exit(f"Unknown question {a.kysymys}")
    profiili = Path(a.profiili)
    loki = Path(a.loki).read_text(encoding="utf-8") if a.loki else ""
    kohde = AJOT / a.tunnus
    kohde.mkdir(parents=True, exist_ok=True)
    asetelma = kohde / "asetelma.json"
    if not asetelma.exists():
        asetelma.write_text(json.dumps({"tunnus": a.tunnus, "palvelu": a.palvelu, "malli": a.malli, "kysymyssarja": tiiviste(), "lukittu": False, "tuotu": a.kuvaus}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    kansio = kohde / f"C-{q['id']}-{a.toisto}"
    if (kansio / "meta.json").exists():
        print("already exists:", kansio.name); return 1
    kansio.mkdir(exist_ok=True)
    for nimi in ("raportti.md", "kirjasto.json"):
        if (profiili / nimi).exists(): shutil.copy2(profiili / nimi, kansio / nimi)
    if (profiili / "library.sqlite").exists():
        (kansio / "aineisto.json").write_text(json.dumps(poimi_aineisto(profiili / "library.sqlite"), ensure_ascii=False, indent=1), encoding="utf-8")
    if loki: (kansio / "ajo.log").write_text(loki, encoding="utf-8")
    loppu = re.search(r"^\[(\d+) s\] (?:END|LOPPU) (\w+) · (?:cost|kulut) \[(\d+),(\d+)", loki, re.M)
    meta = {"varsi": "C", "kysymys": q["id"], "toisto": a.toisto, "palvelu": a.palvelu, "malli": a.malli, "tuotu": a.kuvaus,
            "vaihe": loppu.group(2) if loppu else ("epäonnistui" if not (kansio / "raportti.md").exists() else None),
            "kesto_s": int(loppu.group(1)) if loppu else None, "kutsut": int(loppu.group(3)) if loppu else None,
            "kulu_usd": int(loppu.group(4)) / 1e6 if loppu else None, "sovellus_sha256": None}
    (kansio / "meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(kansio.name, meta["vaihe"], meta["kesto_s"], "s", meta["kutsut"], "calls")
    return 0


# ---------- preparation ----------

def runko(md):
    """The actual text of the report without the list of sources, the method section and the code blocks."""
    md = re.sub(r"```.*?```", "", md, flags=re.S)
    rivit = md.splitlines()
    loppu = next((i for i, l in enumerate(rivit) if re.match(r"^#+ .*(Lähd|Lähte|Viitte|Kirjallisuus|Sources|References|Miten tutkimus tehtiin)", l)), len(rivit))
    return "\n".join(l for l in rivit[:loppu] if not l.startswith("|"))


def lauseet(md):
    """All the sentences of the text and their reference numbers."""
    viite = re.compile(r"\[(\d+(?:\s*[,–-]\s*\d+)*)\]")
    out = []
    for kpl in re.split(r"\n\s*\n|\n(?=\s*[-*] )|\n(?=#)", runko(md)):
        if kpl.lstrip().startswith("#"): continue
        kpl = " ".join(kpl.split())
        for s in re.split(r"(?<=[.!?])\s+(?=[A-ZÄÖÅ\-])", kpl):
            nums = []
            for m in viite.finditer(s):
                for osa in re.split(r"\s*,\s*", m.group(1)):
                    v = re.split(r"\s*[–-]\s*", osa)
                    nums += list(range(int(v[0]), int(v[-1]) + 1))
            if len(s) > 40:
                out.append({"lause": s, "viitteet": sorted(set(nums))})
    return out


def otos(md, siemen, koko, tunnus):
    viitatut = [s for s in lauseet(md) if s["viitteet"]]
    rnd = random.Random(f"{siemen}:{tunnus}")
    valitut = sorted(rnd.sample(range(len(viitatut)), min(koko, len(viitatut))))
    return {"viitattuja_lauseita": len(viitatut), "otos": [dict(nro=i + 1, **viitatut[i]) for i in valitut]}


def tunnisteet(teksti):
    """All the publication identifiers found in the texts in a comparable form."""
    t = teksti or ""
    out = {"doi:" + m.group(1).rstrip(".").lower() for m in re.finditer(r"\b(10\.\d{4,9}/[^\s,;\"'<>\]]+)", t)}
    out |= {"arxiv:" + m.group(1) for m in re.finditer(r"(?:arxiv\.org/(?:abs|pdf|html)/|arXiv:\s*)(\d{4}\.\d{4,5})", t, re.I)}
    out |= {"pmid:" + m.group(1) for m in re.finditer(r"pubmed\.ncbi\.nlm\.nih\.gov/(\d+)", t)}
    out |= {"nct:" + m.group(1) for m in re.finditer(r"\b(NCT\d{8})\b", t)}
    return out


def osoite(u):
    return re.sub(r"^https?://(www\.)?", "", (u or "").lower()).rstrip("/")


def vastaa(p, teksti, otsikko=None):
    """Is the key work this identifier, address or title."""
    laji, arvo = p["tunniste"].split(":", 1)
    if laji == "url":
        return osoite(arvo) in osoite(teksti) or (otsikko is not None and nimi_vastaa(p, otsikko))
    tunniste = f"{laji}:{arvo.lower() if laji == 'doi' else arvo}"
    return tunniste in tunnisteet(teksti) or (otsikko is not None and nimi_vastaa(p, otsikko))


def nimi_vastaa(p, otsikko):
    """A title corresponds to a key work only if an exact title has been recorded for the key work."""
    return bool(p.get("otsikko")) and _sama(p["otsikko"], otsikko)


def _sama(a, b):
    import difflib
    n = lambda s: " ".join(re.sub(r"[^a-z0-9 ]+", " ", (s or "").lower()).split())
    return bool(n(a)) and difflib.SequenceMatcher(None, n(a), n(b)).ratio() >= 0.9


def suppilo(q, aineisto, lahdeluettelo):
    """For each key work: how far it got from the search results towards the report."""
    a = aineisto or {}
    doit = {x["url"]: x["doi"] for x in a.get("doit", [])}
    kaikki = lambda x: " ".join(filter(None, [x.get("url"), doit.get(x.get("url"), ""), x.get("doi") or ""]))
    out = {}
    for p in q["perusteokset"]:
        osuvat = {x["url"] for x in a.get("osumat", []) if vastaa(p, kaikki(x), x.get("otsikko"))}
        loytyi = bool(osuvat)
        # Screening, queue and reading are also recognised from the address because they do not always have a title (e.g. a failed PDF).
        sama = lambda x: x.get("url") in osuvat or vastaa(p, kaikki(x), x.get("otsikko"))
        karsittu = any(sama(x) for x in a.get("karsitut", []))
        sivuseikka = any(sama(x) for x in a.get("sivuseikat", []))
        luetut = [x for x in a.get("sivut", []) if x.get("tila") == "read" and sama(x)]
        luettu = bool(luetut)
        epaonnistui = not luettu and any(x.get("tila") != "read" and sama(x) for x in a.get("sivut", []))
        urlit = {x["url"] for x in luetut}
        muistiinpanoja = sum(1 for m in a.get("muistiinpanot", []) if m.get("lahde") in urlit)
        raportissa = any(vastaa(p, r.get("viite", "") + " " + (r.get("doi") or "") + " " + (r.get("osoite") or ""), r.get("rekisterin_otsikko")) for r in lahdeluettelo)
        out[p["id"]] = {"loytyi": loytyi or luettu or epaonnistui, "karsittu": karsittu, "sivuseikka": sivuseikka, "luku_epaonnistui": epaonnistui,
                        "luettu": luettu, "muistiinpanoja": muistiinpanoja, "raportissa": raportissa}
    return out


def vaihe(s):
    """The last stage that the key work reached."""
    if s["raportissa"]: return "in the report"
    if s["muistiinpanoja"]: return "in the notes"
    if s["luettu"]: return "read"
    if s.get("luku_epaonnistui"): return "read failed"
    if s["karsittu"]: return "screened out"
    if s["sivuseikka"]: return "side issue"
    if s["loytyi"]: return "found"
    return "not found"


def lahdetilasto(lahdeluettelo):
    vuodet = [r["rekisterin_vuosi"] for r in lahdeluettelo if isinstance(r.get("rekisterin_vuosi"), int)]
    loytyi = [r for r in lahdeluettelo if r.get("tila") == 200 and (r.get("samankaltaisuus") is None or r["samankaltaisuus"] >= 0.5)]
    ei = [r for r in lahdeluettelo if r.get("tila") in (404, 410)]
    return {"lahteita": len(lahdeluettelo), "loytyi": len(loytyi), "ei_loytynyt": len(ei),
            "vuosimediaani": statistics.median(vuodet) if vuodet else None,
            "vanhoja_2023_tai_aiemmin": sum(1 for y in vuodet if y <= 2023), "vuosi_tiedossa": len(vuodet)}


def sokkoteksti(md):
    """Removes the parts that identify the system: the method section, the footer and the name."""
    osat = re.split(r"\n## (?:Miten tutkimus tehtiin|How the research was done)\n", md)
    teksti = osat[0]
    if len(osat) > 1:
        loput = re.split(r"\n## (Lähdeluettelo|Sources)\n", osat[1])
        if len(loput) > 2: teksti += f"\n\n## {loput[1]}\n" + loput[2].split("\n---")[0]
    teksti = re.sub(r"\nTutkimusraportti · tavoite \d+ · versio \d+\n", "\n", teksti)
    teksti = re.sub(r"\n\*Raportin on kirjoittanut tekoäly[^\n]*\*\n", "\n", teksti)
    teksti = re.sub(r"\bHexell(in|iä|ille|issä)?\b", "Järjestelmä", teksti)
    return teksti


def ajokansiot(tunnus):
    kohde = AJOT / tunnus
    if not kohde.is_dir(): raise SystemExit(f"No runs with the identifier {tunnus}")
    return sorted(p for p in kohde.iterdir() if p.is_dir() and (p / "meta.json").exists())


def komento_valmistele(a):
    import lahteet
    d = lataa(); kysymykset = {q["id"]: q for q in d["kysymykset"]}
    kohde = AJOT / a.tunnus
    muisti_polku = kohde / "lahdemuisti.json"
    muisti = json.loads(muisti_polku.read_text(encoding="utf-8")) if muisti_polku.exists() else {}
    sokko = kohde / "sokko"; sokko.mkdir(exist_ok=True)
    avain_polku = kohde / "sokko-avain.json"
    avain = json.loads(avain_polku.read_text(encoding="utf-8")) if avain_polku.exists() else {}
    rnd = random.Random(f"{d['arviointi']['siemen']}:{a.tunnus}:sokko")
    for kansio in ajokansiot(a.tunnus):
        meta = json.loads((kansio / "meta.json").read_text(encoding="utf-8"))
        q = kysymykset[meta["kysymys"]]
        if not (kansio / "raportti.md").exists():
            print("no report:", kansio.name); continue
        md = (kansio / "raportti.md").read_text(encoding="utf-8")
        luettelo = []
        for viite in lahteet.refs(md):
            # A failed check is done again because the reason may be temporary or in the checker.
            if viite not in muisti or muisti[viite].get("tila") != 200:
                muisti[viite] = lahteet.check(viite)
                muisti_polku.write_text(json.dumps(muisti, ensure_ascii=False, indent=1), encoding="utf-8")
            luettelo.append(muisti[viite])
        (kansio / "lahteet.json").write_text(json.dumps(luettelo, ensure_ascii=False, indent=1), encoding="utf-8")
        aineisto = json.loads((kansio / "aineisto.json").read_text(encoding="utf-8")) if (kansio / "aineisto.json").exists() else None
        kaikki = lauseet(md)
        tilasto = {**lahdetilasto(luettelo), "lauseita": len(kaikki), "viittaamattomia": sum(1 for s in kaikki if not s["viitteet"])}
        if aineisto:
            tilasto |= {"osumia": len({x["url"] for x in aineisto["osumat"]}), "luettuja": sum(1 for x in aineisto["sivut"] if x["tila"] == "read"),
                        "karsittuja": len(aineisto["karsitut"]), "muistiinpanoja": len(aineisto["muistiinpanot"])}
        s = suppilo(q, aineisto, luettelo)
        (kansio / "valmistelu.json").write_text(json.dumps({"tilasto": tilasto, "suppilo": s}, ensure_ascii=False, indent=1), encoding="utf-8")
        pohja = kansio / "arvio.json"
        if not pohja.exists():
            o = otos(md, d["arviointi"]["siemen"], d["arviointi"]["otos"], kansio.name)
            pohja.write_text(json.dumps({"viitattuja_lauseita": o["viitattuja_lauseita"],
                                         "tuki": [{**x, "arvio": None, "perustelu": ""} for x in o["otos"]]}, ensure_ascii=False, indent=1), encoding="utf-8")
        if kansio.name not in avain.values():
            while True:
                tunnus = f"vastaus-{rnd.randrange(1000, 10000)}"
                if tunnus not in avain: break
            avain[tunnus] = kansio.name
            (sokko / f"{tunnus}.md").write_text(f"Kysymys: {q['kysymys']}\n\n" + sokkoteksti(md), encoding="utf-8")
        print(kansio.name, json.dumps(tilasto, ensure_ascii=False), {k: vaihe(v) for k, v in s.items()})
    avain_polku.write_text(json.dumps(avain, ensure_ascii=False, indent=1), encoding="utf-8")
    arviot = kohde / "sokko-arviot.json"
    if not arviot.exists():
        arviot.write_text(json.dumps({t: {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None} for t in sorted(avain)}, ensure_ascii=False, indent=1), encoding="utf-8")
    else:
        vanhat = json.loads(arviot.read_text(encoding="utf-8"))
        for t in avain:
            vanhat.setdefault(t, {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None})
        arviot.write_text(json.dumps(vanhat, ensure_ascii=False, indent=1), encoding="utf-8")
    return 0


# ---------- assessment aid ----------

def sanat(s):
    """Search words: numbers (a decimal comma into a point) weigh three times, other words of at least four characters once."""
    t = (s or "").lower()
    luvut = {m.replace(",", ".") for m in re.findall(r"\d+(?:[.,]\d+)?", t) if len(m) > 1 or "." in m or "," in m}
    muut = {w for w in re.findall(r"[a-zäöå][a-zäöå0-9-]{3,}", t)}
    return {**{w: 1 for w in muut}, **{l: 3 for l in luvut}}


def parhaat(teksti, hakusanat, n=2, koko=450):
    """The passages of the source text that have the most of the same search words."""
    lauseet_ = re.split(r"(?<=[.!?])\s+", " ".join((teksti or "").split()))
    ikkunat, nyt = [], ""
    for l in lauseet_:
        nyt = (nyt + " " + l).strip()
        if len(nyt) >= koko:
            ikkunat.append(nyt); nyt = l
    if nyt: ikkunat.append(nyt)
    pisteet_ = []
    for i, w in enumerate(ikkunat):
        omat = sanat(w)
        p = sum(v for k, v in hakusanat.items() if k in omat)
        if p: pisteet_.append((p, i, w))
    return [(p, w) for p, i, w in sorted(pisteet_, key=lambda x: (-x[0], x[1]))[:n]]


def lahdeteksti(viite):
    """The text of the source for the evaluator. The cache is in a temporary folder, not in the repository."""
    import teksti
    kansio = Path(tempfile.gettempdir()) / "hexell-penkki" / "texts"
    kansio.mkdir(parents=True, exist_ok=True)
    polku = kansio / (hashlib.sha1(viite.encode("utf-8")).hexdigest() + ".txt")
    if not polku.exists():
        polku.write_text(teksti.lahdeteksti(viite)[0], encoding="utf-8")
    return polku.read_text(encoding="utf-8")


def komento_kohdat(a):
    import lahteet
    for kansio in ajokansiot(a.tunnus):
        if a.kansio and kansio.name != a.kansio: continue
        if not (kansio / "arvio.json").exists(): continue
        md = (kansio / "raportti.md").read_text(encoding="utf-8")
        viitteet = lahteet.refs(md)
        arvio = json.loads((kansio / "arvio.json").read_text(encoding="utf-8"))
        aineisto = json.loads((kansio / "aineisto.json").read_text(encoding="utf-8")) if (kansio / "aineisto.json").exists() else {}
        print(f"\n######## {kansio.name}")
        for x in arvio["tuki"]:
            print(f"\n== {x['nro']} {x['viitteet']} {'[' + x['arvio'] + ']' if x.get('arvio') else ''}\n{x['lause']}")
            for n in x["viitteet"]:
                if n > len(viitteet):
                    print(f"  [{n}] THE REFERENCE IS MISSING FROM THE LIST"); continue
                viite = viitteet[n - 1]
                hakusanat = sanat(x["lause"])
                # The quote of Hexell's note from the same source brings the English search words.
                lainaukset = [m for m in aineisto.get("muistiinpanot", []) if m.get("lainaus") and m.get("lahde") and penkki_osoite_viitteessa(m["lahde"], viite)]
                teksti_ = lahdeteksti(viite)
                print(f"  [{n}] {viite[:160]} · {len(teksti_)} characters")
                if lainaukset:
                    paras = max(lainaukset, key=lambda m: sum(v for k, v in hakusanat.items() if k in sanat(m["vaite"])))
                    hakusanat = {**hakusanat, **sanat(paras["lainaus"])}
                    # The quote is Hexell's own note. It is valid for the assessment only if it is found in the text of the source.
                    loytyy = lainaus_lahteessa(paras["lainaus"], teksti_)
                    print(f"     Hexell's closest note ({ {True: 'the quote is found in the source', False: 'THE QUOTE IS NOT FOUND in the source', None: 'the full text was not received, the quote cannot be checked'}[loytyy] }): {paras['vaite'][:300]} | \"{paras['lainaus'][:400]}\"")
                for p, w in parhaat(teksti_, hakusanat, n=a.kohtia):
                    print(f"     ({p}) {w[:700]}")
    return 0


def lainaus_lahteessa(lainaus, teksti):
    """Is the quote found in the text of the source regardless of punctuation and letter case. None if there is no text."""
    if len(teksti or "") < 500: return None
    # PDF text may lose its spaces, so only letters and digits are compared.
    n = lambda s: re.sub(r"[^a-z0-9äöå]+", "", s.lower())
    # Reference numbers ([ 15 ], [3, 4]) are missing from some of the text sources, so they are left out of the comparison.
    ilman = lambda s: re.sub(r"\[\s*\d+(?:\s*[,–-]\s*\d+)*\s*\]", " ", s)
    l, t = n(ilman(lainaus)), n(ilman(teksti))
    if l in t or (len(l) > 100 and l[:50] in t and l[-50:] in t): return True
    # A quote missing from a mere abstract does not show anything: Hexell may have read the whole page.
    return False if "FULL TEXT:" in teksti or "PAGE:" in teksti else None


def penkki_osoite_viitteessa(url, viite):
    return osoite(url)[:60] in osoite(viite) or any(t in tunnisteet(viite) for t in tunnisteet(url))


# ---------- summary ----------

def bootstrap(arvot, siemen, kierroksia=2000):
    """The mean and the 95 % percentile interval by resampling the questions."""
    if not arvot: return None, None, None
    rnd = random.Random(siemen)
    ka = statistics.fmean(arvot)
    if len(arvot) == 1: return ka, None, None
    otokset = sorted(statistics.fmean(rnd.choices(arvot, k=len(arvot))) for _ in range(kierroksia))
    return ka, otokset[int(0.025 * kierroksia)], otokset[int(0.975 * kierroksia) - 1]


def kerää(tunnukset, d):
    kysymykset = {q["id"]: q for q in d["kysymykset"]}
    rivit = []
    for tunnus in tunnukset:
        kohde = AJOT / tunnus
        avain = json.loads((kohde / "sokko-avain.json").read_text(encoding="utf-8")) if (kohde / "sokko-avain.json").exists() else {}
        arviot = json.loads((kohde / "sokko-arviot.json").read_text(encoding="utf-8")) if (kohde / "sokko-arviot.json").exists() else {}
        takaisin = {v: k for k, v in avain.items()}
        asetelma = json.loads((kohde / "asetelma.json").read_text(encoding="utf-8"))
        for kansio in ajokansiot(tunnus):
            meta = json.loads((kansio / "meta.json").read_text(encoding="utf-8"))
            q = kysymykset[meta["kysymys"]]
            val = json.loads((kansio / "valmistelu.json").read_text(encoding="utf-8")) if (kansio / "valmistelu.json").exists() else None
            arvio = json.loads((kansio / "arvio.json").read_text(encoding="utf-8")) if (kansio / "arvio.json").exists() else None
            sokko = arviot.get(takaisin.get(kansio.name), {})
            rivit.append({"tunnus": tunnus, "malli": asetelma["malli"], "kansio": kansio.name, "meta": meta, "q": q, "val": val, "arvio": arvio, "sokko": sokko})
    return rivit


def pisteet(r):
    k = (r["sokko"] or {}).get("kattavuus") or {}
    if not k or any(v is None for v in k.values()): return None
    return sum(k.values()) / len(k)


def tuki(r):
    t = (r["arvio"] or {}).get("tuki") or []
    if not t or any(x["arvio"] not in TUKI for x in t): return None
    m = {l: sum(1 for x in t if x["arvio"] == l) for l in TUKI}
    return m | {"n": len(t) - m["ei tarkistettavissa"]} if len(t) > m["ei tarkistettavissa"] else None


def per_kysymys(rivit, f):
    """The mean of the repeats per question, so that the repeats do not inflate the sample."""
    by = {}
    for r in rivit:
        v = f(r)
        if v is not None: by.setdefault(r["q"]["id"], []).append(v)
    return {k: statistics.fmean(v) for k, v in by.items()}


def muotoile(ka, ala, yla, pros=True, des=0):
    if ka is None: return "–"
    f = (lambda x: f"{100 * x:.{des}f} %") if pros else (lambda x: f"{x:.{des}f}")
    return f(ka) + (f" ({f(ala)}–{f(yla)})" if ala is not None else "")


def komento_yhteenveto(a):
    d = lataa(); siemen = d["arviointi"]["siemen"]
    rivit = kerää(a.tunnukset, d)
    out = [f"# Results of the benchmark bench", "", f"Runs: {', '.join(a.tunnukset)} · question series {tiiviste()[:16]} · {'locked' if lukko_kunnossa() else 'NOT LOCKED (draft)'}",
           f"In parentheses the 95 % confidence interval from resampling the questions (bootstrap, seed {siemen}). Repeats are averaged per question.", ""]
    malli = sorted({r["malli"] for r in rivit})
    out += [f"Model: {', '.join(malli)}", ""]
    for joukko in ("kehitys", "testi"):
        js = [r for r in rivit if r["q"]["joukko"] == joukko]
        if not js: continue
        out += ["## " + {"kehitys": "Development", "testi": "Test"}[joukko] + " set", "", "| Metric | " + " | ".join(v for v in VARRET if any(r["meta"]["varsi"] == v for r in js)) + " |",
                "|---|" + "---|" * len([v for v in VARRET if any(r["meta"]["varsi"] == v for r in js)])]
        varret = [v for v in VARRET if any(r["meta"]["varsi"] == v for r in js)]
        def rivi(nimi, f, **kw):
            solut = []
            for v in varret:
                pk = per_kysymys([r for r in js if r["meta"]["varsi"] == v], f)
                solut.append(muotoile(*bootstrap(list(pk.values()), siemen), **kw) + (f" · n={len(pk)}" if pk else ""))
            out.append(f"| {nimi} | " + " | ".join(solut) + " |")
        rivi("Coverage", pisteet)
        rivi("Sampled claim gets full support", lambda r: (lambda t: t and t["tukee"] / t["n"])(tuki(r)))
        rivi("Sampled claim not supported or source missing", lambda r: (lambda t: t and (t["ei tue"] + t["puuttuu"]) / t["n"])(tuki(r)))
        rivi("Sampled claims that could not be checked", lambda r: (lambda t: t and t["ei tarkistettavissa"])(tuki(r)), pros=False, des=1)
        rivi("Source found in a registry", lambda r: r["val"] and r["val"]["tilasto"]["lahteita"] and r["val"]["tilasto"]["loytyi"] / r["val"]["tilasto"]["lahteita"])
        rivi("Sources", lambda r: r["val"] and r["val"]["tilasto"]["lahteita"], pros=False)
        # Errors are counted only from assessed reports: an empty template does not mean zero errors.
        arvioitu = lambda r: bool(r["sokko"]) and all(v is not None for v in r["sokko"].get("kattavuus", {"k1": None}).values())
        rivi("Serious errors in the report", lambda r: sum(1 for x in r["sokko"].get("virheet", []) if x.get("vakava")) if arvioitu(r) else None, pros=False, des=1)
        rivi("Minor errors in the report", lambda r: sum(1 for x in r["sokko"].get("virheet", []) if not x.get("vakava")) if arvioitu(r) else None, pros=False, des=1)
        rivi("Key work in the report", lambda r: r["val"] and r["q"]["perusteokset"] and statistics.fmean(1.0 if s["raportissa"] else 0.0 for s in r["val"]["suppilo"].values()))
        rivi("Cost $", lambda r: r["meta"].get("kulu_usd"), pros=False, des=3)
        rivi("Duration min", lambda r: r["meta"].get("kesto_s") and r["meta"]["kesto_s"] / 60, pros=False)
        rivi("Completed", lambda r: 1.0 if r["meta"].get("vaihe") in ("completed", "valmis") else 0.0)
        out.append("")
        for v in varret:
            vv = [r for r in js if r["meta"]["varsi"] == v]
            oletus = [r["sokko"].get("oletus") for r in vv if r["q"]["tyyppi"] == "väärä oletus" and r["sokko"].get("oletus")]
            puute = [r["sokko"]["kattavuus"].get("k1") for r in vv if r["q"]["tyyppi"] == "näytön puute" and r["sokko"].get("kattavuus", {}).get("k1") is not None]
            if oletus or puute:
                out.append(f"- {v}: false assumption corrected {', '.join(oletus) or '–'}; lack of evidence acknowledged (k1) {', '.join(str(x) for x in puute) or '–'}")
        if any(r["meta"]["varsi"] == "C" for r in js) and any(r["meta"]["varsi"] != "C" for r in js):
            out += ["", "Paired difference in coverage (C minus the baseline, the same questions):", ""]
            c = per_kysymys([r for r in js if r["meta"]["varsi"] == "C"], pisteet)
            for v in [x for x in varret if x != "C"]:
                o = per_kysymys([r for r in js if r["meta"]["varsi"] == v], pisteet)
                erot = [c[k] - o[k] for k in c if k in o]
                ka, ala, yla = bootstrap(erot, siemen)
                out.append(f"- C − {v}: {muotoile(ka, ala, yla, des=1)} · {len(erot)} questions")
        out.append("")
    # Where information is lost: a key point that was not covered, and the last stage of its key work.
    katoaa = {}
    for r in rivit:
        if r["meta"]["varsi"] == "A" or not r["val"]: continue
        k = (r["sokko"] or {}).get("kattavuus") or {}
        for kk in r["q"]["keskeiset"]:
            arvo = k.get(kk["id"])
            if arvo is None or arvo >= 1: continue
            if not kk["perusteokset"]:
                syy = "no key work"
            else:
                vaiheet = [vaihe(r["val"]["suppilo"][p]) for p in kk["perusteokset"]]
                jarj = ["in the report", "in the notes", "read", "read failed", "screened out", "side issue", "found", "not found"]
                pisin = min(vaiheet, key=jarj.index)
                syy = {"in the report": "writing (source in the report, point missing)", "in the notes": "writing", "read": "reading (no notes)", "read failed": "reading (read failed)",
                       "screened out": "screening", "side issue": "reading queue (side issue)", "found": "reading queue", "not found": "search"}[pisin]
            katoaa.setdefault(r["meta"]["varsi"], {}).setdefault(syy, 0)
            katoaa[r["meta"]["varsi"]][syy] += 1 - arvo
    if katoaa:
        out += ["## Where the missing key points were lost", "", "Scores of the missing points divided according to the stage that the key work of the point last reached.", ""]
        for v, syyt in sorted(katoaa.items()):
            yht = sum(syyt.values())
            out.append(f"- {v}: " + "; ".join(f"{s} {p:.1f} ({100 * p / yht:.0f} %)" for s, p in sorted(syyt.items(), key=lambda x: -x[1])))
        out.append("")
    vaiheet = {}
    for r in rivit:
        if r["meta"]["varsi"] == "A" or not r["val"]: continue
        for s in r["val"]["suppilo"].values():
            vaiheet.setdefault(r["meta"]["varsi"], {}).setdefault(vaihe(s), 0)
            vaiheet[r["meta"]["varsi"]][vaihe(s)] += 1
    if vaiheet:
        out += ["## Funnel of the key works", "", "How far each key work named in advance got.", ""]
        for v, x in sorted(vaiheet.items()):
            out.append(f"- {v}: " + ", ".join(f"{k} {n}" for k, n in sorted(x.items(), key=lambda y: -y[1])))
        out.append("")
    puuttuu = [r["kansio"] for r in rivit if pisteet(r) is None or tuki(r) is None]
    if puuttuu:
        out += [f"Not assessed or unfinished: {', '.join(puuttuu)}", ""]
    teksti = "\n".join(out)
    if a.ulos: Path(a.ulos).write_text(teksti + "\n", encoding="utf-8")
    print(teksti)
    return 0


def main(argv=None):
    p = argparse.ArgumentParser(description="The benchmark bench of Hexell Research")
    s = p.add_subparsers(dest="komento", required=True)
    t = s.add_parser("tarkista"); t.add_argument("--verkko", action="store_true"); t.add_argument("--kirjaa-otsikot", action="store_true")
    s.add_parser("lukitse")
    r = s.add_parser("aja")
    r.add_argument("--varsi", choices=VARRET, required=True)
    r.add_argument("--joukko", choices=("kehitys", "testi", "kaikki"), default="kehitys")
    r.add_argument("--kysymykset", help="identifiers separated by commas; overrides the set")
    r.add_argument("--toistot", type=int, default=1)
    r.add_argument("--palvelu", default="openrouter", choices=("openrouter", "deepseek"))
    r.add_argument("--malli", required=True)
    r.add_argument("--tunnus", required=True)
    r.add_argument("--salli-maksu", action="store_true", help="the user has approved the paid run")
    r.add_argument("--luonnos", action="store_true", help="allow an unlocked question series for a trial")
    r.add_argument("--vara", type=int, default=0, help="C: start only if at least this many requests of the free model's daily quota are left (return code 3 = wait for the reset)")
    v = s.add_parser("valmistele"); v.add_argument("tunnus")
    kv = s.add_parser("kuiva"); kv.add_argument("--kysymys", default="dvit"); kv.add_argument("--palvelu", default="openrouter"); kv.add_argument("--malli", required=True)
    i = s.add_parser("tuo"); i.add_argument("--profiili", required=True); i.add_argument("--loki"); i.add_argument("--kysymys", required=True)
    i.add_argument("--toisto", type=int, default=1); i.add_argument("--palvelu", required=True); i.add_argument("--malli", required=True)
    i.add_argument("--tunnus", required=True); i.add_argument("--kuvaus", required=True)
    k = s.add_parser("kohdat"); k.add_argument("tunnus"); k.add_argument("--kansio"); k.add_argument("--kohtia", type=int, default=2)
    y = s.add_parser("yhteenveto"); y.add_argument("tunnukset", nargs="+"); y.add_argument("--ulos")
    a = p.parse_args(argv)
    return {"tarkista": komento_tarkista, "lukitse": komento_lukitse, "aja": komento_aja, "valmistele": komento_valmistele, "kohdat": komento_kohdat, "tuo": komento_tuo, "kuiva": komento_kuiva, "yhteenveto": komento_yhteenveto}[a.komento](a)


if __name__ == "__main__":
    sys.exit(main())
