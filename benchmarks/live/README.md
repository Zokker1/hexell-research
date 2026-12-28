# Benchmark bench

The quality of Hexell Research is measured with real runs, questions recorded in advance and against two baselines. The method is described in the [evaluation contract](../../docs/EVALUATION.md) (decision D51).

| Arm | What it does |
|---|---|
| A | The same model answers directly without searching. |
| B | A simple search: at most three searches, the same free databases, the first 12 hits are read and the model writes in one call. |
| C | Hexell through the real application: Custom, Brief, the free science and health databases, limit $0.80. |

## Questions

[questions.json](questions.json) contains 16 questions: medicine, artificial intelligence, the environment, and economy and society. The question types are effect, state of knowledge, comparison, false premise and lack of evidence. Each question has six key points and 1–4 key works whose identifiers have been checked in Crossref, arXiv or on the publisher's site. The key points and key works are material for the evaluator only, and they are not sent to any arm.

Eight questions are in the development set and eight in the test set. Four of the development questions have already been used in earlier comparisons. The test set is not used to guide corrections.

## Running

In PowerShell from the root of the project. Python 3.12 and Node.js. Arms A and B need the program from `cargo build --locked -p hexel-bench`, arm C the application `hexel-research.exe`. The keys are in the application's own key store, and the bench does not read or print them.

~~~powershell
python -I -X utf8 benchmarks/live/bench.py check --online
python -I -X utf8 benchmarks/live/bench.py lock
python -I -X utf8 benchmarks/live/bench.py dry --model nvidia/nemotron-3.5-super-vl:free
python -I -X utf8 benchmarks/live/bench.py run --arm C --subset development --repeats 2 --model nvidia/nemotron-3.5-super-vl:free --run-id development-1
python -I -X utf8 benchmarks/live/bench.py prepare development-1
python -I -X utf8 benchmarks/live/bench.py passages development-1
python -I -X utf8 benchmarks/live/bench.py summary development-1 --out-file benchmarks/live/runs/development-1/RESULTS.md
~~~

- `lock` requires that the status of the question series is `hyväksytty` (approved). After that a run refuses if the series is changed.
- A paid model requires the option `--allow-paid`. It is used only with the user's separate permission.
- A finished run is skipped, and a failed run remains visible and is not silently repeated.
- `prepare` checks the lists of sources in registries, draws the claim samples, calculates the funnel of the key works and makes the named reports anonymous for assessing coverage.
- `dry` starts the application with a temporary profile and checks the settings and consent text of arm C. The study is not started, and the model is not called.
- `import` imports a C run made outside the bench into the same form. An imported run is marked, and it is not counted as a measurement of the locked series.
- `passages` shows the evaluator the best-matching passages of the cited source. It also shows Hexell's closest note and tells whether its quote is found in the source. PDF sources are read with the same isolated reader as in the application (`hexell-bench pdf`). The texts of the sources stay in a temporary folder and do not come into the repository.

The reports, source checks, assessments and result tables of the runs are saved in the folder `runs/<run-id>/`. The repository contains only the reports and assessments of the series `c3-nemotron`. The collected raw data (`aineisto.json`, `kirjasto.json` and `lahdemuisti.json`) stays on the developer's own computer because it contains many quotations from other people's publications.

## Assessment

- **Support for claims** is recorded in the file `runs/<run-id>/<run>/arvio.json` with a short justification. The classes are supports, partly, does not support, missing and cannot be checked. The last means that the evaluator did not get the text of the source. Such claims are left out of the denominator of the shares, and their number is shown separately.
- **Coverage, factual errors and correction of a false premise** are recorded anonymously in the file `runs/<run-id>/sokko-arviot.json`.
- The key to the anonymous reports is in the file `sokko-avain.json`, which the evaluator does not open before the assessment.

## Glossary of the saved files

The questions, answers and gradings are in Finnish, and so are the file names, keys and values of the saved data. They are kept because the question series is locked with a hash and the recorded runs use the same format.

| In the files | Meaning |
|---|---|
| `asetelma.json`, `meta.json`, `tulos.json` | setup of the series, information about one run, result of arms A and B |
| `raportti.md`, `aineisto.json`, `kirjasto.json`, `ajo.log` | report, material of the funnel, the application's library, run log |
| `lahteet.json`, `lahdemuisti.json`, `valmistelu.json` | source check, its cache, statistics and funnel |
| `arvio.json`, `sokko-arviot.json`, `sokko-avain.json`, `sokko/` | support grading, blind grading, key to the blind reports, blind reports |
| `kysymykset`, `kysymys`, `joukko` (`kehitys`, `testi`), `ala`, `tyyppi`, `tuore`, `oletus` | questions, question, subset (development, test), field, type, recent, assumption |
| `keskeiset`, `perusteokset`, `tunniste`, `nimi`, `otsikko` | key points, key works, identifier, name, title |
| `varsi`, `toisto`, `palvelu`, `malli`, `vaihe`, `syy`, `virhe`, `kulu_usd`, `kesto_s`, `kutsut` | arm, repeat, service, model, final state, reason, error, cost, duration, calls |
| `osumat`, `karsitut`, `sivuseikat`, `sivut`, `muistiinpanot`, `haut` | hits, screened out, side issues, pages, notes, searches |
| `tuki`: `tukee`, `osittain`, `ei tue`, `puuttuu`, `ei tarkistettavissa` | support: supports, partly, does not support, missing, cannot be checked |
| `kattavuus`, `virheet`, `vakava` | coverage, errors, serious |
| `tila`: `luonnos`, `hyväksytty` | state: draft, approved |

## Tests

~~~powershell
python -I -X utf8 -m unittest discover -s benchmarks/live -p "test_*.py"
cargo test --locked -p hexel-bench
~~~
