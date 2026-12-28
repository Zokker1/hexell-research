"""Offline tests of the benchmark bench. Run: python -I -X utf8 -m unittest discover -s benchmarks/live -p "test_*.py" """
import copy, json, sqlite3, sys, tempfile, unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import penkki


class Sarja(unittest.TestCase):
    def test_kysymyssarja_kelpaa(self):
        self.assertEqual(penkki.tarkista_rakenne(penkki.lataa()), [])

    def test_rakennevirheet_huomataan(self):
        d = penkki.lataa()
        rikki = copy.deepcopy(d); rikki["kysymykset"][0]["keskeiset"].pop()
        self.assertTrue(any("six" in v for v in penkki.tarkista_rakenne(rikki)))
        rikki = copy.deepcopy(d); rikki["kysymykset"][0]["keskeiset"][0]["perusteokset"] = ["p9"]
        self.assertTrue(any("unknown key work" in v for v in penkki.tarkista_rakenne(rikki)))
        rikki = copy.deepcopy(d); next(q for q in rikki["kysymykset"] if q["tyyppi"] == "väärä oletus").pop("oletus")
        self.assertTrue(any("the assumption is missing" in v for v in penkki.tarkista_rakenne(rikki)))
        rikki = copy.deepcopy(d); rikki["kysymykset"][0]["joukko"] = "testi"
        self.assertTrue(any("there must be 8" in v for v in penkki.tarkista_rakenne(rikki)))
        rikki = copy.deepcopy(d); rikki["kysymykset"][0]["perusteokset"][0]["tunniste"] = "doi:ei-tunniste"
        self.assertTrue(any("identifier" in v for v in penkki.tarkista_rakenne(rikki)))

    def test_lukitus_vaatii_hyvaksynnan_ja_huomaa_muutoksen(self):
        with tempfile.TemporaryDirectory() as t:
            sarja, lukko = Path(t) / "k.json", Path(t) / "l.json"
            d = penkki.lataa(); d["tila"] = "luonnos"  # the test does not depend on the state of the real series
            sarja.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
            with mock.patch.object(penkki, "KYSYMYKSET", sarja), mock.patch.object(penkki, "LUKKO", lukko):
                self.assertEqual(penkki.komento_lukitse(None), 1)  # a draft
                self.assertFalse(lukko.exists())
                d["tila"] = "hyväksytty"; sarja.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
                self.assertEqual(penkki.komento_lukitse(None), 0)
                self.assertTrue(penkki.lukko_kunnossa())
                d["kysymykset"][0]["keskeiset"][0]["teksti"] += " Muutettu."
                sarja.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
                self.assertFalse(penkki.lukko_kunnossa())


class Ajo(unittest.TestCase):
    def args(self, **kw):
        a = dict(varsi="A", joukko="kehitys", kysymykset="dvit", toistot=1, palvelu="openrouter", malli="a/b:free", tunnus="koe", salli_maksu=False, luonnos=True, vara=0)
        a.update(kw)
        return mock.Mock(**a)

    def test_maksullinen_malli_vaatii_luvan_eika_kaynnista_mitaan(self):
        with mock.patch.object(penkki.subprocess, "run", side_effect=AssertionError("must not run")):
            self.assertEqual(penkki.komento_aja(self.args(palvelu="deepseek", malli="deepseek-flash")), 2)
            self.assertEqual(penkki.komento_aja(self.args(malli="a/b")), 2)
            self.assertEqual(penkki.komento_aja(self.args(malli="a/b:free:x")), 2)

    def test_lukitsematon_sarja_vaatii_luonnosvalitsimen(self):
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "LUKKO", Path(t) / "ei.json"), \
                mock.patch.object(penkki.subprocess, "run", side_effect=AssertionError("must not run")):
            self.assertEqual(penkki.komento_aja(self.args(luonnos=False)), 1)

    def test_varsille_annetaan_vain_kysymys(self):
        d = penkki.lataa(); q = next(x for x in d["kysymykset"] if x["id"] == "dvit")
        salaiset = [k["teksti"] for k in q["keskeiset"]] + [p["tunniste"] for p in q["perusteokset"]]
        nahty = []
        def run(args, **kw):
            nahty.append(" ".join(map(str, args)))
            for a in args:
                if str(a).endswith("tehtava.json"): nahty.append(Path(a).read_text(encoding="utf-8"))
            return mock.Mock(returncode=0)
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki.subprocess, "run", side_effect=run), \
                mock.patch.object(penkki, "penkkiohjelma", return_value=Path("p.exe")), mock.patch.object(penkki, "sovellus", return_value=Path("s.exe")):
            for v in "AB":
                k = Path(t) / v; k.mkdir(); penkki.aja_ab(v, q, k, "openrouter", "a/b:free", d)
            k = Path(t) / "C"; k.mkdir(); penkki.aja_c(q, k, "openrouter", "a/b:free", Path(t) / "prof")
        self.assertEqual(len(nahty), 5)
        self.assertEqual(sum(q["kysymys"] in n for n in nahty), 3)  # the task of A and B and the driver of C
        self.assertFalse([s for s in salaiset for n in nahty if s in n])

    def test_loppuva_kiintio_ei_kirjaa_epaonnistunutta_ajoa(self):
        tulos = {"kiintio": True, "jaljella": 40, "vaihe": None}
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "AJOT", Path(t)), \
                mock.patch.object(penkki, "aja_c", return_value=tulos) as c, mock.patch.object(penkki, "sovellus", return_value=Path(t) / "s.exe"):
            (Path(t) / "s.exe").write_bytes(b"")
            self.assertEqual(penkki.komento_aja(self.args(varsi="C", vara=150)), 3)
            self.assertEqual(c.call_args.args[-1], 150)
            self.assertFalse((Path(t) / "koe" / "C-dvit-1").exists())
            # The next attempt runs the same item and does not regard it as finished.
            c.return_value = {"vaihe": None}
            self.assertEqual(penkki.komento_aja(self.args(varsi="C", vara=150)), 0)
            self.assertEqual(json.loads((Path(t) / "koe" / "C-dvit-1" / "meta.json").read_text(encoding="utf-8"))["vaihe"], "epäonnistui")

    def test_c_varsi_ei_kayta_julkaisukoostetta(self):
        # The release build ignores HEXEL_TEST_HOME and would open the user's own profile.
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "ROOT", Path(t)):
            (Path(t) / "target/release").mkdir(parents=True); (Path(t) / "target/release/hexel-research.exe").write_bytes(b"")
            with self.assertRaises(SystemExit): penkki.sovellus()
            (Path(t) / "target/debug").mkdir(parents=True); (Path(t) / "target/debug/hexel-research.exe").write_bytes(b"")
            self.assertEqual(penkki.sovellus(), Path(t) / "target/debug/hexel-research.exe")

    def test_ilmainen_malli_tunnistetaan_tarkasti(self):
        self.assertTrue(penkki.ilmainen("openrouter", "nvidia/nemotron-3.5-super-vl:free"))
        for p, m in [("deepseek", "a/b:free"), ("openrouter", "openrouter/free"), ("openrouter", "a/b"), ("openrouter", "a/b/c:free")]:
            self.assertFalse(penkki.ilmainen(p, m), (p, m))

    def test_aineisto_poimitaan_testiprofiilin_kirjastosta(self):
        with tempfile.TemporaryDirectory() as t:
            db = Path(t) / "library.sqlite"
            c = sqlite3.connect(db)
            c.execute("create table library(run_id, goal_rev, kind, key, value)")
            rows = [("named", "https://pubmed.ncbi.nlm.nih.gov/1/", json.dumps("Otsikko")), ("doi", "https://pubmed.ncbi.nlm.nih.gov/1/", json.dumps("10.1/x")),
                    ("skip", "https://a.org/s", json.dumps({"title": "Ohi", "reason": "ei koske aihetta"})),
                    ("page", "https://pubmed.ncbi.nlm.nih.gov/1/", json.dumps({"status": "read", "title": "Otsikko", "notes": 2})),
                    ("note", "n1", json.dumps({"source": {"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "paragraph": 3, "version": "v"}, "claim": "Väite", "quote": "Quote"})),
                    ("query", "q", json.dumps({"query": "vitamin d", "status": "ok", "hits": 3, "engine": "science"}))]
            c.executemany("insert into library values ('r', 1, ?, ?, ?)", rows); c.commit(); c.close()
            a = penkki.poimi_aineisto(db)
        self.assertEqual(a["osumat"], [{"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "otsikko": "Otsikko"}])
        self.assertEqual(a["doit"][0]["doi"], "10.1/x")
        self.assertEqual(a["muistiinpanot"], [{"lahde": "https://pubmed.ncbi.nlm.nih.gov/1/", "vaite": "Väite", "lainaus": "Quote"}])
        self.assertEqual((a["karsitut"][0]["syy"], a["sivut"][0]["tila"], a["haut"][0]["osumia"]), ("ei koske aihetta", "read", 3))


RAPORTTI = """# Otsikko

Ensimmäinen viitattu lause on tässä ja se on riittävän pitkä [1]. Toinen lause viittaa kahteen lähteeseen ja jatkuu vielä [2, 3].
Kolmas lause ilman viitettä on myös tarpeeksi pitkä tähän testiin.

- Luettelon kohta viittaa välille ja on myös riittävän pitkä [1–3].

## Miten tutkimus tehtiin

Hexell luki lähteet ja kirjoitti tämän menetelmäosion lauseen, jossa on viite [4].

## Lähdeluettelo

[1] Martineau ym. 2017. https://doi.org/10.1136/bmj.i6583
[2] Liu ym. Lost in the Middle. arXiv:2307.03172
[3] Muu lähde. https://example.org/x
"""


class Valmistelu(unittest.TestCase):
    def test_otos_on_toistettava_ja_ohittaa_menetelman_ja_luettelon(self):
        a = penkki.otos(RAPORTTI, 1, 15, "C-dvit-1")
        self.assertEqual(a, penkki.otos(RAPORTTI, 1, 15, "C-dvit-1"))
        self.assertEqual(a["viitattuja_lauseita"], 3)
        self.assertEqual([o["viitteet"] for o in a["otos"]], [[1], [2, 3], [1, 2, 3]])
        self.assertFalse(any("menetelmäosion" in o["lause"] for o in a["otos"]))
        kaikki = penkki.lauseet(RAPORTTI)
        self.assertEqual(sum(1 for s in kaikki if not s["viitteet"]), 1)
        self.assertEqual(len(penkki.otos(RAPORTTI, 1, 2, "x")["otos"]), 2)

    def test_suppilo_seuraa_perusteosta_hausta_raporttiin(self):
        q = {"perusteokset": [
            {"id": "p1", "tunniste": "doi:10.1136/bmj.i6583", "nimi": "Martineau"},
            {"id": "p2", "tunniste": "arxiv:2307.03172", "nimi": "Liu"},
            {"id": "p3", "tunniste": "doi:10.9999/karsittu", "nimi": "K"},
            {"id": "p4", "tunniste": "doi:10.9999/puuttuu", "nimi": "P"},
            {"id": "p5", "tunniste": "url:https://www.who.int/julkaisu", "nimi": "WHO", "otsikko": "Microplastics in drinking-water"},
            {"id": "p6", "tunniste": "arxiv:2401.00001", "nimi": "Liu", "otsikko": "Lost in the Middle: How Language Models Use Long Contexts"}]}
        aineisto = {
            "osumat": [{"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "otsikko": "Martineau"}, {"url": "https://arxiv.org/abs/2307.03172", "otsikko": "Lost"},
                       {"url": "https://k.org/1", "otsikko": "K"}, {"url": "https://kopio.org/who", "otsikko": "Microplastics in Drinking-Water"},
                       {"url": "https://direct.mit.edu/tacl/x.pdf", "otsikko": "Lost in the Middle: How Language Models Use Long Contexts"}],
            "doit": [{"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "doi": "10.1136/BMJ.I6583"}, {"url": "https://k.org/1", "doi": "10.9999/karsittu"}],
            "karsitut": [{"url": "https://k.org/1", "otsikko": "K"}],
            "sivuseikat": [],
            "sivut": [{"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "tila": "read"}, {"url": "https://arxiv.org/abs/2307.03172", "tila": "read"},
                      {"url": "https://direct.mit.edu/tacl/x.pdf", "tila": "failed"}],
            "muistiinpanot": [{"lahde": "https://pubmed.ncbi.nlm.nih.gov/1/", "vaite": "x"}],
        }
        luettelo = [{"viite": "Martineau ym. 2017. https://doi.org/10.1136/bmj.i6583", "doi": "10.1136/bmj.i6583"}]
        s = penkki.suppilo(q, aineisto, luettelo)
        self.assertEqual({k: penkki.vaihe(v) for k, v in s.items()},
                         {"p1": "in the report", "p2": "read", "p3": "screened out", "p4": "not found", "p5": "found", "p6": "read failed"})
        self.assertEqual(s["p1"]["muistiinpanoja"], 1)
        # The title is enough only when an exact title has been recorded for the key work.
        self.assertFalse(penkki.suppilo({"perusteokset": [{"id": "p", "tunniste": "doi:10.1/a", "nimi": "Martineau"}]}, aineisto, [])["p"]["loytyi"])

    def test_sokkoteksti_poistaa_jarjestelman_tunnisteet(self):
        t = penkki.sokkoteksti(RAPORTTI + "\n---\nalatunniste\n")
        self.assertNotIn("Hexell", t); self.assertNotIn("menetelmäosion", t)
        self.assertIn("## Lähdeluettelo", t); self.assertNotIn("alatunniste", t)


class Tuonti(unittest.TestCase):
    def test_ulkopuolinen_ajo_tuodaan_ja_merkitaan(self):
        # The log line of the present driver and that of the runs made before the translation.
        for loppurivi in ("[5 s] SETTINGS: x\n[2158 s] END completed · cost [96,1500,0,0]\n", "[5 s] ASETUKSET: x\n[2158 s] LOPPU completed · kulut [96,1500,0,0]\n"):
            with self.subTest(loppurivi):
                with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "AJOT", Path(t) / "ajot"):
                    prof = Path(t) / "prof"; prof.mkdir()
                    (prof / "raportti.md").write_text(RAPORTTI, encoding="utf-8")
                    c = sqlite3.connect(prof / "library.sqlite"); c.execute("create table library(run_id, goal_rev, kind, key, value)"); c.commit(); c.close()
                    (Path(t) / "ajo.log").write_text(loppurivi, encoding="utf-8")
                    args = mock.Mock(kysymys="dvit", profiili=str(prof), loki=str(Path(t) / "ajo.log"), tunnus="c3", toisto=1, palvelu="openrouter", malli="a/b:free", kuvaus="ennen penkkiä")
                    self.assertEqual(penkki.komento_tuo(args), 0)
                    meta = json.loads((Path(t) / "ajot/c3/C-dvit-1/meta.json").read_text(encoding="utf-8"))
                    self.assertEqual((meta["vaihe"], meta["kesto_s"], meta["kutsut"], meta["kulu_usd"], meta["tuotu"]), ("completed", 2158, 96, 0.0015, "ennen penkkiä"))
                    self.assertFalse(json.loads((Path(t) / "ajot/c3/asetelma.json").read_text(encoding="utf-8"))["lukittu"])
                    self.assertEqual(penkki.komento_tuo(args), 1)  # the same run is not imported twice


class Arvioimaton(unittest.TestCase):
    def test_tyhja_arviopohja_ei_nayta_nollaa_virhetta(self):
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "AJOT", Path(t)):
            k = Path(t) / "koe" / "A-dvit-1"; k.mkdir(parents=True)
            (k.parent / "asetelma.json").write_text(json.dumps({"malli": "a/b:free"}), encoding="utf-8")
            (k / "meta.json").write_text(json.dumps({"varsi": "A", "kysymys": "dvit", "vaihe": "valmis"}), encoding="utf-8")
            (k.parent / "sokko-avain.json").write_text(json.dumps({"vastaus-1": "A-dvit-1"}), encoding="utf-8")
            (k.parent / "sokko-arviot.json").write_text(json.dumps({"vastaus-1": {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None}}), encoding="utf-8")
            ulos = Path(t) / "t.md"
            penkki.komento_yhteenveto(mock.Mock(tunnukset=["koe"], ulos=str(ulos)))
            teksti = ulos.read_text(encoding="utf-8")
        self.assertIn("| Serious errors in the report | – |", teksti)
        self.assertIn("| Coverage | – |", teksti)
        self.assertIn("Not assessed or unfinished: A-dvit-1", teksti)


class Apu(unittest.TestCase):
    def test_osuvin_kohta_loytyy_luvuista_ja_lainauksesta(self):
        lahde = ("Background text about other things. " * 20) + "The risk ratio was 0.97 (95% CI 0.94 to 1.00) for adults receiving daily doses. " + ("Unrelated closing words here. " * 20)
        hakusanat = penkki.sanat("Riskisuhde oli 0,97 (95 % LV 0,94–1,00) aikuisilla [1].")
        (p, kohta), = penkki.parhaat(lahde, hakusanat, n=1)
        self.assertIn("0.97", kohta); self.assertGreaterEqual(p, 9)
        self.assertEqual(penkki.parhaat("Ei yhtään samaa.", hakusanat), [])

    def test_lainauksen_tarkistus(self):
        lahde = "FULL TEXT: " + "Intro. " * 100 + "Protective effects were seen in those receiving daily or weekly vitamin D (adjusted OR 0.81)." + " Outro." * 100
        self.assertTrue(penkki.lainaus_lahteessa("protective effects were seen in those receiving daily or weekly vitamin D", lahde))
        self.assertFalse(penkki.lainaus_lahteessa("Protective effects were seen in all participants", lahde))
        self.assertIsNone(penkki.lainaus_lahteessa("mitä tahansa", "lyhyt"))
        self.assertIsNone(penkki.lainaus_lahteessa("Protective effects were seen in all participants", lahde.replace("FULL TEXT:", "ABSTRACT:")))
        self.assertTrue(penkki.lainaus_lahteessa("weekly vitamin D (adjusted OR 0.81)", lahde.replace(" ", "")))
        self.assertTrue(penkki.lainaus_lahteessa("seen in those receiving [ 15 ] daily or weekly", lahde))


class Yhteenveto(unittest.TestCase):
    def test_luottamusvali(self):
        self.assertEqual(penkki.bootstrap([0.5, 0.5, 0.5], 1), (0.5, 0.5, 0.5))
        ka, ala, yla = penkki.bootstrap([0.0, 1.0] * 5, 1)
        self.assertEqual(ka, 0.5); self.assertTrue(0.1 < ala < 0.5 < yla < 0.9)
        self.assertEqual(penkki.bootstrap([], 1), (None, None, None))

    def test_taulukko_ja_katoamiskohdat_lasketaan_arvioista(self):
        d = penkki.lataa()
        q = next(x for x in d["kysymykset"] if x["id"] == "dvit")
        with tempfile.TemporaryDirectory() as t, mock.patch.object(penkki, "AJOT", Path(t)):
            kohde = Path(t) / "koe"; kohde.mkdir()
            (kohde / "asetelma.json").write_text(json.dumps({"malli": "a/b:free"}), encoding="utf-8")
            avain, arviot = {}, {}
            for varsi, kattavuus, vaiheet in [("A", [1, 0, 0, 0, 0, 0], None), ("C", [1, 1, 0.5, 0, 1, 0], {"p1": "raportissa", "p2": "karsittu", "p3": "ei löytynyt"}), ("B", [1, 1, 0.5, 1, 1, 0], {"p1": "luku epäonnistui", "p2": "luettu", "p3": "luettu"})]:
                k = kohde / f"{varsi}-dvit-1"; k.mkdir()
                (k / "meta.json").write_text(json.dumps({"varsi": varsi, "kysymys": "dvit", "vaihe": "valmis", "kulu_usd": 0.0, "kesto_s": 600}), encoding="utf-8")
                tila = lambda v: {"loytyi": v != "ei löytynyt", "karsittu": v == "karsittu", "sivuseikka": False, "luku_epaonnistui": v == "luku epäonnistui",
                                  "luettu": v in ("raportissa", "luettu"), "muistiinpanoja": int(v == "raportissa"), "raportissa": v == "raportissa"}
                (k / "valmistelu.json").write_text(json.dumps({"tilasto": {"lahteita": 4, "loytyi": 3}, "suppilo": {p: tila(v) for p, v in (vaiheet or {"p1": "ei löytynyt", "p2": "ei löytynyt", "p3": "ei löytynyt"}).items()}}), encoding="utf-8")
                (k / "arvio.json").write_text(json.dumps({"tuki": [{"arvio": "tukee"}, {"arvio": "ei tue"}, {"arvio": "ei tarkistettavissa"}]}), encoding="utf-8")
                avain[f"vastaus-{varsi}"] = k.name
                arviot[f"vastaus-{varsi}"] = {"kattavuus": {f"k{i + 1}": v for i, v in enumerate(kattavuus)}, "virheet": [{"vakava": True}] if varsi == "A" else [], "oletus": None}
            (kohde / "sokko-avain.json").write_text(json.dumps(avain), encoding="utf-8")
            (kohde / "sokko-arviot.json").write_text(json.dumps(arviot), encoding="utf-8")
            ulos = Path(t) / "tulos.md"
            penkki.komento_yhteenveto(mock.Mock(tunnukset=["koe"], ulos=str(ulos)))
            teksti = ulos.read_text(encoding="utf-8")
        self.assertIn("| Coverage | 17 % · n=1 | 75 % · n=1 | 58 % · n=1 |", teksti)
        self.assertIn("| Sampled claim gets full support | 50 % · n=1 | 50 % · n=1 | 50 % · n=1 |", teksti)
        self.assertIn("| Sampled claims that could not be checked | 1.0 · n=1 | 1.0 · n=1 | 1.0 · n=1 |", teksti)
        self.assertIn("| Serious errors in the report | 1.0 · n=1 | 0.0 · n=1 | 0.0 · n=1 |", teksti)
        self.assertIn("C − A: 41.7 %", teksti); self.assertIn("C − B: -16.7 %", teksti)
        self.assertIn("| Minor errors in the report | 0.0 · n=1 | 0.0 · n=1 | 0.0 · n=1 |", teksti)
        self.assertIn("- B: read 2, read failed 1", teksti)
        # C's missing points: k3 (0.5) and k4 (1) because of the search or screening, k6 without a key work.
        self.assertIn("- C: ", teksti)
        self.assertIn("- B: no key work 1.0 (67 %); reading (read failed) 0.5 (33 %)", teksti)
        rivi = next(l for l in teksti.splitlines() if l.startswith("- C: ") and "search" in l)
        self.assertIn("search 1.0", rivi); self.assertIn("no key work 1.0", rivi); self.assertIn("writing (source in the report, point missing) 0.5", rivi)


if __name__ == "__main__":
    unittest.main()
