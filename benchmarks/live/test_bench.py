"""Offline tests of the benchmark bench. Run: python -I -X utf8 -m unittest discover -s benchmarks/live -p "test_*.py" """
import copy, json, sqlite3, sys, tempfile, unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench


class Series(unittest.TestCase):
    def test_question_series_is_valid(self):
        self.assertEqual(bench.check_structure(bench.load()), [])

    def test_structural_errors_are_noticed(self):
        d = bench.load()
        broken = copy.deepcopy(d); broken["kysymykset"][0]["keskeiset"].pop()
        self.assertTrue(any("six" in v for v in bench.check_structure(broken)))
        broken = copy.deepcopy(d); broken["kysymykset"][0]["keskeiset"][0]["perusteokset"] = ["p9"]
        self.assertTrue(any("unknown key work" in v for v in bench.check_structure(broken)))
        broken = copy.deepcopy(d); next(q for q in broken["kysymykset"] if q["tyyppi"] == "väärä oletus").pop("oletus")
        self.assertTrue(any("the assumption is missing" in v for v in bench.check_structure(broken)))
        broken = copy.deepcopy(d); broken["kysymykset"][0]["joukko"] = "testi"
        self.assertTrue(any("there must be 8" in v for v in bench.check_structure(broken)))
        broken = copy.deepcopy(d); broken["kysymykset"][0]["perusteokset"][0]["tunniste"] = "doi:ei-tunniste"
        self.assertTrue(any("identifier" in v for v in bench.check_structure(broken)))

    def test_locking_needs_approval_and_notices_a_change(self):
        with tempfile.TemporaryDirectory() as t:
            series, lock = Path(t) / "k.json", Path(t) / "l.json"
            d = bench.load(); d["tila"] = "luonnos"  # the test does not depend on the state of the real series
            series.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
            with mock.patch.object(bench, "QUESTIONS", series), mock.patch.object(bench, "LOCK", lock):
                self.assertEqual(bench.cmd_lock(None), 1)  # a draft
                self.assertFalse(lock.exists())
                d["tila"] = "hyväksytty"; series.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
                self.assertEqual(bench.cmd_lock(None), 0)
                self.assertTrue(bench.lock_ok())
                d["kysymykset"][0]["keskeiset"][0]["teksti"] += " Muutettu."
                series.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
                self.assertFalse(bench.lock_ok())


class Running(unittest.TestCase):
    def args(self, **kw):
        a = dict(arm="A", subset="development", questions="dvit", repeats=1, service="openrouter", model="a/b:free", run_id="koe", allow_paid=False, draft=True, reserve=0)
        a.update(kw)
        return mock.Mock(**a)

    def test_paid_model_needs_permission_and_starts_nothing(self):
        with mock.patch.object(bench.subprocess, "run", side_effect=AssertionError("must not run")):
            self.assertEqual(bench.cmd_run(self.args(service="deepseek", model="deepseek-flash")), 2)
            self.assertEqual(bench.cmd_run(self.args(model="a/b")), 2)
            self.assertEqual(bench.cmd_run(self.args(model="a/b:free:x")), 2)

    def test_unlocked_series_needs_the_draft_option(self):
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "LOCK", Path(t) / "none.json"), \
                mock.patch.object(bench.subprocess, "run", side_effect=AssertionError("must not run")):
            self.assertEqual(bench.cmd_run(self.args(draft=False)), 1)

    def test_arms_get_only_the_question(self):
        d = bench.load(); q = next(x for x in d["kysymykset"] if x["id"] == "dvit")
        secrets = [k["teksti"] for k in q["keskeiset"]] + [p["tunniste"] for p in q["perusteokset"]]
        seen = []
        def run(args, **kw):
            seen.append(" ".join(map(str, args)))
            for a in args:
                if str(a).endswith("task.json"): seen.append(Path(a).read_text(encoding="utf-8"))
            return mock.Mock(returncode=0)
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench.subprocess, "run", side_effect=run), \
                mock.patch.object(bench, "bench_program", return_value=Path("p.exe")), mock.patch.object(bench, "application", return_value=Path("s.exe")):
            for v in "AB":
                k = Path(t) / v; k.mkdir(); bench.run_ab(v, q, k, "openrouter", "a/b:free", d)
            k = Path(t) / "C"; k.mkdir(); bench.run_c(q, k, "openrouter", "a/b:free", Path(t) / "prof")
        self.assertEqual(len(seen), 5)
        self.assertEqual(sum(q["kysymys"] in n for n in seen), 3)  # the task of A and B and the driver of C
        self.assertFalse([s for s in secrets for n in seen if s in n])

    def test_quota_running_out_does_not_record_a_failed_run(self):
        result = {"kiintio": True, "jaljella": 40, "vaihe": None}
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "RUNS", Path(t)), \
                mock.patch.object(bench, "run_c", return_value=result) as c, mock.patch.object(bench, "application", return_value=Path(t) / "s.exe"):
            (Path(t) / "s.exe").write_bytes(b"")
            self.assertEqual(bench.cmd_run(self.args(arm="C", reserve=150)), 3)
            self.assertEqual(c.call_args.args[-1], 150)
            self.assertFalse((Path(t) / "koe" / "C-dvit-1").exists())
            # The next attempt runs the same item and does not regard it as finished.
            c.return_value = {"vaihe": None}
            self.assertEqual(bench.cmd_run(self.args(arm="C", reserve=150)), 0)
            self.assertEqual(json.loads((Path(t) / "koe" / "C-dvit-1" / "meta.json").read_text(encoding="utf-8"))["vaihe"], "epäonnistui")

    def test_arm_c_does_not_use_the_release_build(self):
        # The release build ignores HEXEL_TEST_HOME and would open the user's own profile.
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "ROOT", Path(t)):
            (Path(t) / "target/release").mkdir(parents=True); (Path(t) / "target/release/hexel-research.exe").write_bytes(b"")
            with self.assertRaises(SystemExit): bench.application()
            (Path(t) / "target/debug").mkdir(parents=True); (Path(t) / "target/debug/hexel-research.exe").write_bytes(b"")
            self.assertEqual(bench.application(), Path(t) / "target/debug/hexel-research.exe")

    def test_free_model_is_recognised_strictly(self):
        self.assertTrue(bench.is_free("openrouter", "nvidia/nemotron-3.5-super-vl:free"))
        for p, m in [("deepseek", "a/b:free"), ("openrouter", "openrouter/free"), ("openrouter", "a/b"), ("openrouter", "a/b/c:free")]:
            self.assertFalse(bench.is_free(p, m), (p, m))

    def test_material_is_extracted_from_the_test_profile_library(self):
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
            a = bench.extract_material(db)
        self.assertEqual(a["osumat"], [{"url": "https://pubmed.ncbi.nlm.nih.gov/1/", "otsikko": "Otsikko"}])
        self.assertEqual(a["doit"][0]["doi"], "10.1/x")
        self.assertEqual(a["muistiinpanot"], [{"lahde": "https://pubmed.ncbi.nlm.nih.gov/1/", "vaite": "Väite", "lainaus": "Quote"}])
        self.assertEqual((a["karsitut"][0]["syy"], a["sivut"][0]["tila"], a["haut"][0]["osumia"]), ("ei koske aihetta", "read", 3))


REPORT = """# Otsikko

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


class Preparation(unittest.TestCase):
    def test_sample_is_repeatable_and_skips_method_and_source_list(self):
        a = bench.claim_sample(REPORT, 1, 15, "C-dvit-1")
        self.assertEqual(a, bench.claim_sample(REPORT, 1, 15, "C-dvit-1"))
        self.assertEqual(a["viitattuja_lauseita"], 3)
        self.assertEqual([o["viitteet"] for o in a["otos"]], [[1], [2, 3], [1, 2, 3]])
        self.assertFalse(any("menetelmäosion" in o["lause"] for o in a["otos"]))
        everything = bench.sentences(REPORT)
        self.assertEqual(sum(1 for s in everything if not s["viitteet"]), 1)
        self.assertEqual(len(bench.claim_sample(REPORT, 1, 2, "x")["otos"]), 2)

    def test_funnel_follows_a_key_work_from_search_to_report(self):
        q = {"perusteokset": [
            {"id": "p1", "tunniste": "doi:10.1136/bmj.i6583", "nimi": "Martineau"},
            {"id": "p2", "tunniste": "arxiv:2307.03172", "nimi": "Liu"},
            {"id": "p3", "tunniste": "doi:10.9999/karsittu", "nimi": "K"},
            {"id": "p4", "tunniste": "doi:10.9999/puuttuu", "nimi": "P"},
            {"id": "p5", "tunniste": "url:https://www.who.int/julkaisu", "nimi": "WHO", "otsikko": "Microplastics in drinking-water"},
            {"id": "p6", "tunniste": "arxiv:2401.00001", "nimi": "Liu", "otsikko": "Lost in the Middle: How Language Models Use Long Contexts"}]}
        material = {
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
        checked_sources = [{"viite": "Martineau ym. 2017. https://doi.org/10.1136/bmj.i6583", "doi": "10.1136/bmj.i6583"}]
        s = bench.funnel(q, material, checked_sources)
        self.assertEqual({k: bench.stage(v) for k, v in s.items()},
                         {"p1": "in the report", "p2": "read", "p3": "screened out", "p4": "not found", "p5": "found", "p6": "read failed"})
        self.assertEqual(s["p1"]["muistiinpanoja"], 1)
        # The title is enough only when an exact title has been recorded for the key work.
        self.assertFalse(bench.funnel({"perusteokset": [{"id": "p", "tunniste": "doi:10.1/a", "nimi": "Martineau"}]}, material, [])["p"]["loytyi"])

    def test_blind_text_removes_identifying_parts(self):
        t = bench.blind_text(REPORT + "\n---\nalatunniste\n")
        self.assertNotIn("Hexell", t); self.assertNotIn("menetelmäosion", t)
        self.assertIn("## Lähdeluettelo", t); self.assertNotIn("alatunniste", t)


class Import(unittest.TestCase):
    def test_outside_run_is_imported_and_marked(self):
        # The log line of the present driver and that of the runs made before the translation.
        for end_line in ("[5 s] SETTINGS: x\n[2158 s] END completed · cost [96,1500,0,0]\n", "[5 s] ASETUKSET: x\n[2158 s] LOPPU completed · kulut [96,1500,0,0]\n"):
            with self.subTest(end_line):
                with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "RUNS", Path(t) / "runs"):
                    prof = Path(t) / "prof"; prof.mkdir()
                    (prof / "raportti.md").write_text(REPORT, encoding="utf-8")
                    c = sqlite3.connect(prof / "library.sqlite"); c.execute("create table library(run_id, goal_rev, kind, key, value)"); c.commit(); c.close()
                    (Path(t) / "ajo.log").write_text(end_line, encoding="utf-8")
                    args = mock.Mock(question="dvit", profile=str(prof), run_log=str(Path(t) / "ajo.log"), run_id="c3", repeat=1, service="openrouter", model="a/b:free", description="ennen penkkiä")
                    self.assertEqual(bench.cmd_import(args), 0)
                    meta = json.loads((Path(t) / "runs/c3/C-dvit-1/meta.json").read_text(encoding="utf-8"))
                    self.assertEqual((meta["vaihe"], meta["kesto_s"], meta["kutsut"], meta["kulu_usd"], meta["tuotu"]), ("completed", 2158, 96, 0.0015, "ennen penkkiä"))
                    self.assertFalse(json.loads((Path(t) / "runs/c3/asetelma.json").read_text(encoding="utf-8"))["lukittu"])
                    self.assertEqual(bench.cmd_import(args), 1)  # the same run is not imported twice


class Ungraded(unittest.TestCase):
    def test_empty_grading_template_does_not_show_zero_errors(self):
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "RUNS", Path(t)):
            k = Path(t) / "koe" / "A-dvit-1"; k.mkdir(parents=True)
            (k.parent / "asetelma.json").write_text(json.dumps({"malli": "a/b:free"}), encoding="utf-8")
            (k / "meta.json").write_text(json.dumps({"varsi": "A", "kysymys": "dvit", "vaihe": "valmis"}), encoding="utf-8")
            (k.parent / "sokko-avain.json").write_text(json.dumps({"vastaus-1": "A-dvit-1"}), encoding="utf-8")
            (k.parent / "sokko-arviot.json").write_text(json.dumps({"vastaus-1": {"kattavuus": {f"k{i}": None for i in range(1, 7)}, "virheet": [], "oletus": None}}), encoding="utf-8")
            out_file = Path(t) / "t.md"
            bench.cmd_summary(mock.Mock(run_ids=["koe"], out_file=str(out_file)))
            text = out_file.read_text(encoding="utf-8")
        self.assertIn("| Serious errors in the report | – |", text)
        self.assertIn("| Coverage | – |", text)
        self.assertIn("Not assessed or unfinished: A-dvit-1", text)


class Aid(unittest.TestCase):
    def test_best_passage_is_found_from_numbers_and_quote(self):
        source = ("Background text about other things. " * 20) + "The risk ratio was 0.97 (95% CI 0.94 to 1.00) for adults receiving daily doses. " + ("Unrelated closing words here. " * 20)
        search_words = bench.words("Riskisuhde oli 0,97 (95 % LV 0,94–1,00) aikuisilla [1].")
        (p, passage), = bench.best_passages(source, search_words, n=1)
        self.assertIn("0.97", passage); self.assertGreaterEqual(p, 9)
        self.assertEqual(bench.best_passages("Ei yhtään samaa.", search_words), [])

    def test_quote_check(self):
        source = "FULL TEXT: " + "Intro. " * 100 + "Protective effects were seen in those receiving daily or weekly vitamin D (adjusted OR 0.81)." + " Outro." * 100
        self.assertTrue(bench.quote_in_source("protective effects were seen in those receiving daily or weekly vitamin D", source))
        self.assertFalse(bench.quote_in_source("Protective effects were seen in all participants", source))
        self.assertIsNone(bench.quote_in_source("mitä tahansa", "lyhyt"))
        self.assertIsNone(bench.quote_in_source("Protective effects were seen in all participants", source.replace("FULL TEXT:", "ABSTRACT:")))
        self.assertTrue(bench.quote_in_source("weekly vitamin D (adjusted OR 0.81)", source.replace(" ", "")))
        self.assertTrue(bench.quote_in_source("seen in those receiving [ 15 ] daily or weekly", source))


class Summary(unittest.TestCase):
    def test_confidence_interval(self):
        self.assertEqual(bench.bootstrap([0.5, 0.5, 0.5], 1), (0.5, 0.5, 0.5))
        mean, low, high = bench.bootstrap([0.0, 1.0] * 5, 1)
        self.assertEqual(mean, 0.5); self.assertTrue(0.1 < low < 0.5 < high < 0.9)
        self.assertEqual(bench.bootstrap([], 1), (None, None, None))

    def test_table_and_places_of_loss_are_calculated_from_gradings(self):
        d = bench.load()
        q = next(x for x in d["kysymykset"] if x["id"] == "dvit")
        with tempfile.TemporaryDirectory() as t, mock.patch.object(bench, "RUNS", Path(t)):
            target = Path(t) / "koe"; target.mkdir()
            (target / "asetelma.json").write_text(json.dumps({"malli": "a/b:free"}), encoding="utf-8")
            blind_key, gradings = {}, {}
            for arm, coverage, stages in [("A", [1, 0, 0, 0, 0, 0], None), ("C", [1, 1, 0.5, 0, 1, 0], {"p1": "raportissa", "p2": "karsittu", "p3": "ei löytynyt"}), ("B", [1, 1, 0.5, 1, 1, 0], {"p1": "luku epäonnistui", "p2": "luettu", "p3": "luettu"})]:
                k = target / f"{arm}-dvit-1"; k.mkdir()
                (k / "meta.json").write_text(json.dumps({"varsi": arm, "kysymys": "dvit", "vaihe": "valmis", "kulu_usd": 0.0, "kesto_s": 600}), encoding="utf-8")
                state = lambda v: {"loytyi": v != "ei löytynyt", "karsittu": v == "karsittu", "sivuseikka": False, "luku_epaonnistui": v == "luku epäonnistui",
                                  "luettu": v in ("raportissa", "luettu"), "muistiinpanoja": int(v == "raportissa"), "raportissa": v == "raportissa"}
                (k / "valmistelu.json").write_text(json.dumps({"tilasto": {"lahteita": 4, "loytyi": 3}, "suppilo": {p: state(v) for p, v in (stages or {"p1": "ei löytynyt", "p2": "ei löytynyt", "p3": "ei löytynyt"}).items()}}), encoding="utf-8")
                (k / "arvio.json").write_text(json.dumps({"tuki": [{"arvio": "tukee"}, {"arvio": "ei tue"}, {"arvio": "ei tarkistettavissa"}]}), encoding="utf-8")
                blind_key[f"vastaus-{arm}"] = k.name
                gradings[f"vastaus-{arm}"] = {"kattavuus": {f"k{i + 1}": v for i, v in enumerate(coverage)}, "virheet": [{"vakava": True}] if arm == "A" else [], "oletus": None}
            (target / "sokko-avain.json").write_text(json.dumps(blind_key), encoding="utf-8")
            (target / "sokko-arviot.json").write_text(json.dumps(gradings), encoding="utf-8")
            out_file = Path(t) / "tulos.md"
            bench.cmd_summary(mock.Mock(run_ids=["koe"], out_file=str(out_file)))
            text = out_file.read_text(encoding="utf-8")
        self.assertIn("| Coverage | 17 % · n=1 | 75 % · n=1 | 58 % · n=1 |", text)
        self.assertIn("| Sampled claim gets full support | 50 % · n=1 | 50 % · n=1 | 50 % · n=1 |", text)
        self.assertIn("| Sampled claims that could not be checked | 1.0 · n=1 | 1.0 · n=1 | 1.0 · n=1 |", text)
        self.assertIn("| Serious errors in the report | 1.0 · n=1 | 0.0 · n=1 | 0.0 · n=1 |", text)
        self.assertIn("C − A: 41.7 %", text); self.assertIn("C − B: -16.7 %", text)
        self.assertIn("| Minor errors in the report | 0.0 · n=1 | 0.0 · n=1 | 0.0 · n=1 |", text)
        self.assertIn("- B: read 2, read failed 1", text)
        # C's missing points: k3 (0.5) and k4 (1) because of the search or screening, k6 without a key work.
        self.assertIn("- C: ", text)
        self.assertIn("- B: no key work 1.0 (67 %); reading (read failed) 0.5 (33 %)", text)
        row = next(l for l in text.splitlines() if l.startswith("- C: ") and "search" in l)
        self.assertIn("search 1.0", row); self.assertIn("no key work 1.0", row); self.assertIn("writing (source in the report, point missing) 0.5", row)


if __name__ == "__main__":
    unittest.main()
