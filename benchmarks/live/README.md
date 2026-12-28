# Benchmark bench

The quality of Hexell Research is measured with real runs, questions recorded in advance and against two baselines. The method is described in the [evaluation contract](../../docs/EVALUATION.md) (decision D51).

| Arm | What it does |
|---|---|
| A | The same model answers directly without searching. |
| B | A simple search: at most three searches, the same free databases, the first 12 hits are read and the model writes in one call. |
| C | Hexell through the real application: Custom, Brief, the free science and health databases, limit $0.80. |

## Questions

[kysymykset.json](kysymykset.json) contains 16 questions: medicine, artificial intelligence, the environment, and economy and society. The question types are effect, state of knowledge, comparison, false premise and lack of evidence. Each question has six key points and 1–4 key works whose identifiers have been checked in Crossref, arXiv or on the publisher's site. The key points and key works are material for the evaluator only, and they are not sent to any arm.

Eight questions are in the development set and eight in the test set. Four of the development questions have already been used in earlier comparisons. The test set is not used to guide corrections.

## Running

In PowerShell from the root of the project. Python 3.12 and Node.js. Arms A and B need the program from `cargo build --locked -p hexel-bench`, arm C the application `hexel-research.exe`. The keys are in the application's own key store, and the bench does not read or print them.

~~~powershell
python -I -X utf8 benchmarks/live/penkki.py tarkista --verkko
python -I -X utf8 benchmarks/live/penkki.py lukitse
python -I -X utf8 benchmarks/live/penkki.py kuiva --malli nvidia/nemotron-3.5-super-vl:free
python -I -X utf8 benchmarks/live/penkki.py aja --varsi C --joukko kehitys --toistot 2 --malli nvidia/nemotron-3.5-super-vl:free --tunnus kehitys-1
python -I -X utf8 benchmarks/live/penkki.py valmistele kehitys-1
python -I -X utf8 benchmarks/live/penkki.py kohdat kehitys-1
python -I -X utf8 benchmarks/live/penkki.py yhteenveto kehitys-1 --ulos benchmarks/live/ajot/kehitys-1/TULOKSET.md
~~~

- `lukitse` (lock) requires that the status of the question series is `hyväksytty` (approved). After that a run refuses if the series is changed.
- A paid model requires the option `--salli-maksu` (allow payment). It is used only with the user's separate permission.
- A finished run is skipped, and a failed run remains visible and is not silently repeated.
- `valmistele` (prepare) checks the lists of sources in registries, draws the claim samples, calculates the funnel of the key works and makes the named reports anonymous for assessing coverage.
- `kuiva` (dry) starts the application with a temporary profile and checks the settings and consent text of arm C. The study is not started, and the model is not called.
- `tuo` (import) imports a C run made outside the bench into the same form. An imported run is marked, and it is not counted as a measurement of the locked series.
- `kohdat` (passages) shows the evaluator the best-matching passages of the cited source. It also shows Hexell's closest note and tells whether its quote is found in the source. PDF sources are read with the same isolated reader as in the application (`hexell-penkki pdf`). The texts of the sources stay in a temporary folder and do not come into the repository.

The reports, source checks, assessments and result tables of the runs are saved in the folder `ajot/<tunnus>/`. The repository contains only the reports and assessments of the series `c3-nemotron`. The collected raw data (`aineisto.json`, `kirjasto.json` and `lahdemuisti.json`) stays on the developer's own computer because it contains many quotations from other people's publications.

## Assessment

- **Support for claims** is recorded in the file `ajot/<tunnus>/<ajo>/arvio.json` with a short justification. The classes are supports, partly, does not support, missing and cannot be checked. The last means that the evaluator did not get the text of the source. Such claims are left out of the denominator of the shares, and their number is shown separately.
- **Coverage, factual errors and correction of a false premise** are recorded anonymously in the file `ajot/<tunnus>/sokko-arviot.json`.
- The key to the anonymous reports is in the file `sokko-avain.json`, which the evaluator does not open before the assessment.

## Tests

~~~powershell
python -I -X utf8 -m unittest discover -s benchmarks/live -p "test_*.py"
cargo test --locked -p hexel-bench
~~~
