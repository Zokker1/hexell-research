"""Hakee lähteen tiivistelmän ja avoimen kokotekstin arvioijalle: DOI Europe PMC:stä, arXiv-tunnus arXivista, muu osoite suoraan.
Kokotekstit pidetään vain väliaikaiskansiossa, eikä niitä tallenneta repoon."""
import json, re, sys, html, urllib.parse, os
sys.path.insert(0, os.path.dirname(__file__))
from lahteet import get
def strip(x):
    x = re.sub(r"<(script|style)[^>]*>.*?</\1>", " ", x, flags=re.S | re.I)
    return html.unescape(re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", x)))
def pdf_teksti(osoite):
    """PDF luetaan hexell-penkki-ohjelman kautta samalla eristetyllä lukijalla kuin sovelluksessa."""
    import subprocess, tempfile, urllib.request
    juuri = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    ohjelma = next((p for p in (os.path.join(juuri, "target", k, "hexell-penkki.exe") for k in ("release", "debug")) if os.path.exists(p)), None)
    if not ohjelma: return "PDF: hexell-penkki puuttuu, tekstiä ei luettu"
    req = urllib.request.Request(osoite, headers={"User-Agent": "HexellResearch-eval/0.1", "Accept": "application/pdf"})
    with tempfile.TemporaryDirectory() as t:
        polku = os.path.join(t, "lahde.pdf")
        with urllib.request.urlopen(req, timeout=60) as r, open(polku, "wb") as f:
            f.write(r.read(30_000_000))
        p = subprocess.run([ohjelma, "pdf", polku], capture_output=True, timeout=300)
    return "KOKOTEKSTI: " + p.stdout.decode("utf-8", "replace") if p.returncode == 0 else "PDF: lukija ei saanut tekstiä"
def lahdeteksti(ref):
    doi = re.search(r"\b(10\.\d{4,9}/[^\s,;]+)", ref); arx = re.search(r"arxiv\.org/(?:abs|pdf|html)/(\d{4}\.\d{4,5})", ref)
    url = re.search(r"https?://[^\s)>\]]+", ref); parts = []
    pmc = re.search(r"pmc\.ncbi\.nlm\.nih\.gov/articles/(PMC\d+)", ref); pmid = re.search(r"pubmed\.ncbi\.nlm\.nih\.gov/(\d+)", ref)
    if (pmc or pmid) and not doi:
        q = f"PMCID:{pmc.group(1)}" if pmc else f"EXT_ID:{pmid.group(1)} AND SRC:MED"
        st, body, _ = get("https://www.ebi.ac.uk/europepmc/webservices/rest/search?format=json&resultType=core&query=" + urllib.parse.quote(q))
        hits = json.loads(body)["resultList"]["result"] if st == 200 else []
        if hits:
            h = hits[0]; parts.append("TIIVISTELMÄ: " + strip(h.get("abstractText", "")))
            if h.get("pmcid") and h.get("isOpenAccess") == "Y":
                st, x, _ = get(f"https://www.ebi.ac.uk/europepmc/webservices/rest/{h['pmcid']}/fullTextXML", "application/xml")
                if st == 200: parts.append("KOKOTEKSTI: " + strip(x))
    elif doi:
        d = doi.group(1).rstrip(".")
        st, body, _ = get("https://www.ebi.ac.uk/europepmc/webservices/rest/search?format=json&resultType=core&query=" + urllib.parse.quote(f'DOI:"{d}"'))
        hits = json.loads(body)["resultList"]["result"] if st == 200 else []
        if hits:
            h = hits[0]; parts.append("TIIVISTELMÄ: " + strip(h.get("abstractText", "")))
            if h.get("pmcid") and h.get("isOpenAccess") == "Y":
                st, x, _ = get(f"https://www.ebi.ac.uk/europepmc/webservices/rest/{h['pmcid']}/fullTextXML", "application/xml")
                if st == 200: parts.append("KOKOTEKSTI: " + strip(x))
    elif arx:
        a = arx.group(1)
        st, body, _ = get("https://export.arxiv.org/api/query?id_list=" + a, "application/atom+xml")
        m = re.search(r"<summary>(.*?)</summary>", body or "", re.S)
        if m: parts.append("TIIVISTELMÄ: " + " ".join(m.group(1).split()))
        st, x, _ = get("https://arxiv.org/html/" + a, "text/html")
        if st == 200: parts.append("KOKOTEKSTI: " + strip(x))
    elif url:
        st, x, _ = get(url.group(0).rstrip("."), "text/html,*/*")
        if st == 200: parts.append("SIVU: " + strip(x))
    if (pmc or pmid) and not any(p.startswith("KOKOTEKSTI") for p in parts):
        # Europe PMC ei löydä kaikkia PMC-julkaisuja. NCBI:n BioC-rajapinta antaa avoimen tekstin PMC-tunnuksella.
        st, body, _ = get(f"https://www.ncbi.nlm.nih.gov/research/bionlp/RESTful/pmcoa.cgi/BioC_json/{pmc.group(1) if pmc else pmid.group(1)}/unicode")
        try:
            docs = json.loads(body) if st == 200 else []
            docs = docs if isinstance(docs, list) else [docs]
            kohdat = [p.get("text", "") for d in docs for doc in d.get("documents", []) for p in doc.get("passages", [])]
            if kohdat: parts.append("KOKOTEKSTI: " + " ".join(kohdat))
        except ValueError:
            pass
    if any(p.split(": ", 1)[-1].lstrip().startswith("%PDF") for p in parts):
        parts = [p for p in parts if not p.split(": ", 1)[-1].lstrip().startswith("%PDF")] + [pdf_teksti(url.group(0).rstrip("."))]
    return "\n\n".join(parts), any(p.startswith("KOKOTEKSTI") or p.startswith("SIVU") for p in parts)
if __name__ == "__main__":
    t, full = lahdeteksti(sys.argv[1])
    print(len(t), "kokoteksti" if full else "vain tiivistelmä")
