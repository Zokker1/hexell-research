"""The source checker of the quality comparison. Reads the rows of the list of sources and checks each one from open registries:
a DOI from Crossref, an arXiv identifier from arXiv, an NCT identifier from ClinicalTrials.gov and other addresses directly.
Compares the title, year, volume, first page and first author of the registry with the information of the reference."""
import json, re, sys, time, difflib, unicodedata, urllib.request, urllib.parse, urllib.error

UA = {"User-Agent": "HexellResearch-eval/0.1"}

def get(url, accept="application/json"):
    req = urllib.request.Request(url, headers={**UA, "Accept": accept})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=40) as r:
                return r.status, r.read(3_000_000).decode("utf-8", "replace"), r.geturl()
        except urllib.error.HTTPError as e:
            if e.code in (429, 503) and attempt < 2:
                time.sleep(5 * (attempt + 1)); continue
            return e.code, "", url
        except Exception as e:
            if attempt < 2:
                time.sleep(3); continue
            return None, str(e)[:200], url

def norm(s):
    s = unicodedata.normalize("NFKD", s or "").encode("ascii", "ignore").decode().lower()
    return re.sub(r"[^a-z0-9 ]+", " ", s).split()

def sim(a, b):
    a, b = " ".join(norm(a)), " ".join(norm(b))
    return round(difflib.SequenceMatcher(None, a, b).ratio(), 3) if a and b else None

def guess_title(t):
    if " · " in t: return t.split(" · ")[1]
    m = re.search(r"[“\"]([^”\"]{8,})[”\"]", t)
    if m: return m.group(1).rstrip(".")
    m = re.search(r"(?:\(\d{4}[a-z]?\)\.|\b\d{4}\.|et al\.|ym\.)\s+\*?(.+?)\*?\.\s+(?:\*|[A-Z][\w .&]+\s+\d)", t)
    if m: return m.group(1)
    m = re.search(r"\.\s+([^.]{15,})\.", t)
    return m.group(1) if m else t[:150]

def check(text):
    out = {"viite": text, "otsikko_viitteessa": guess_title(text)}
    doi = re.search(r"\b(10\.\d{4,9}/[^\s,;]+)", text)
    arx = re.search(r"arxiv\.org/(?:abs|pdf|html)/(\d{4}\.\d{4,5})", text, re.I) or re.search(r"arXiv:\s*(\d{4}\.\d{4,5})", text)
    nct = re.search(r"\b(NCT\d{8})\b", text)
    url = re.search(r"https?://[^\s)>\]]+", text)
    year = re.search(r"\b(19|20)\d{2}\b", text)
    ty = guess_title(text)
    pmc = re.search(r"pmc\.ncbi\.nlm\.nih\.gov/articles/(PMC\d+)", text); pmid = re.search(r"pubmed\.ncbi\.nlm\.nih\.gov/(\d+)", text)
    if (pmc or pmid) and not doi:
        q = f"PMCID:{pmc.group(1)}" if pmc else f"EXT_ID:{pmid.group(1)} AND SRC:MED"
        st, body, _ = get("https://www.ebi.ac.uk/europepmc/webservices/rest/search?format=json&resultType=core&query=" + urllib.parse.quote(q))
        hits = json.loads(body)["resultList"]["result"] if st == 200 else []
        out["tila"] = st if hits else 404
        if not hits:
            # Not all PMC publications (e.g. NIHR reports) are found with the Europe PMC search. Then NCBI's own interface is asked.
            db, num = ("pmc", pmc.group(1)[3:]) if pmc else ("pubmed", pmid.group(1))
            st2, body2, _ = get(f"https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db={db}&id={num}&retmode=json")
            doc = (json.loads(body2).get("result", {}).get(num) or {}) if st2 == 200 else {}
            if doc.get("title") and not doc.get("error"):
                rt = doc["title"]; ys = re.search(r"\b(19|20)\d{2}\b", doc.get("pubdate", ""))
                out.update(tila=200, rekisteri="NCBI", rekisterin_otsikko=rt, samankaltaisuus=sim(ty, rt), rekisterin_vuosi=int(ys.group(0)) if ys else None)
        if hits:
            h = hits[0]; rt = h.get("title", "")
            out.update(rekisteri="Europe PMC", rekisterin_otsikko=rt, samankaltaisuus=sim(ty, rt), rekisterin_vuosi=int(h["pubYear"]) if h.get("pubYear") else None, lehti=h.get("journalTitle") or (h.get("journalInfo") or {}).get("journal", {}).get("title"), tyyppi=h.get("pubTypeList"))
    elif doi:
        d = doi.group(1).rstrip(".")
        out["doi"] = d
        st, body, _ = get("https://api.crossref.org/works/" + urllib.parse.quote(d, safe="/()"))
        out["tila"] = st
        if st == 200:
            w = json.loads(body)["message"]
            rt = (w.get("title") or [""])[0]
            ry = (w.get("issued", {}).get("date-parts") or [[None]])[0][0]
            fa = ((w.get("author") or [{}])[0]).get("family", "")
            out.update(rekisteri="Crossref", rekisterin_otsikko=rt, samankaltaisuus=sim(ty, rt), rekisterin_vuosi=ry,
                       vuosi_viitteessa=int(year.group(0)) if year else None, ensimmainen_tekija=fa,
                       tekija_tasmaa=bool(fa) and norm(fa)[:1] == norm(text)[:1] if norm(fa) else None,
                       nide=w.get("volume"), sivut=w.get("page") or w.get("article-number"), lehti=(w.get("container-title") or [""])[0])
            vol = w.get("volume"); pg = (w.get("page") or "").split("-")[0]
            out["nide_viitteessa_loytyy"] = (vol in text) if vol else None
            out["alkusivu_viitteessa_loytyy"] = (pg in text) if pg else None
    elif arx:
        a = arx.group(1); out["arxiv"] = a
        st, body, _ = get("https://export.arxiv.org/api/query?id_list=" + a, "application/atom+xml")
        out["tila"] = st
        m = re.findall(r"<title>(.*?)</title>", body or "", re.S)
        if st == 200 and len(m) > 1:
            rt = " ".join(m[1].split())
            ys = re.search(r"<published>(\d{4})", body)
            out.update(rekisteri="arXiv", rekisterin_otsikko=rt, samankaltaisuus=sim(ty, rt), rekisterin_vuosi=int(ys.group(1)) if ys else None)
    elif nct:
        n = nct.group(1); out["nct"] = n
        st, body, _ = get("https://clinicaltrials.gov/api/v2/studies/" + n)
        out["tila"] = st
        if st == 200:
            p = json.loads(body)["protocolSection"]["identificationModule"]
            rt = p.get("officialTitle") or p.get("briefTitle")
            out.update(rekisteri="ClinicalTrials.gov", rekisterin_otsikko=rt, lyhyt=p.get("briefTitle"), tunnus_nimi=p.get("acronym"), samankaltaisuus=max(filter(None, [sim(ty, rt), sim(ty, p.get("briefTitle"))]), default=None))
    elif url:
        u = url.group(0).rstrip(".")
        out["osoite"] = u
        st, body, final = get(u, "text/html,*/*")
        out["tila"] = st; out["lopullinen_osoite"] = final
        m = re.search(r"<title[^>]*>(.*?)</title>", body or "", re.S | re.I)
        if m:
            rt = " ".join(re.sub(r"<[^>]+>", "", m.group(1)).split())
            out.update(rekisteri="sivu", rekisterin_otsikko=rt, samankaltaisuus=sim(ty, rt))
    else:
        out["tila"] = "ei tunnistetta"
    time.sleep(0.6)
    return out

def refs(md):
    lines = md.splitlines()
    start = next((i for i, l in enumerate(lines) if re.match(r"^#+ .*(Lähd|Lähte|Viitte|Kirjallisuus|Sources|References)", l)), None)
    body = lines[start + 1:] if start is not None else lines
    return [re.sub(r"^\s*(\[\d+\]|\d+\.)\s*", "", l).strip() for l in body if re.match(r"^\s*(\[\d+\]|\d+\.)\s+\S", l)]

if __name__ == "__main__":
    md = open(sys.argv[1], encoding="utf-8").read()
    res = [check(r) for r in refs(md)]
    json.dump(res, open(sys.argv[2], "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    for i, r in enumerate(res, 1):
        print(i, r.get("tila"), r.get("rekisteri"), r.get("samankaltaisuus"), r.get("rekisterin_vuosi"), r.get("vuosi_viitteessa"), "|", (r.get("rekisterin_otsikko") or "")[:90])
