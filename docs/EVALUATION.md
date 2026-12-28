# Demonstrating research quality

Lock the task, the expected essential findings, the permitted material and the evaluation method before the run. Keep the answer key out of the model's reach. Keep the source versions, driver version, model settings, tools, times, failures and prices. Use the [test material](../benchmarks/cases.json) as a starting point. Isolate the evaluator's information from the inputs.

The file cases.json is a collection for the evaluator only. The driver separates the question, the permitted material, the commands sent during the run and the secret evaluation criteria already before the run is started. Do not send the fixture description as such to the model. Form source documents from it so that the identifiers and page locators can be verified. In the steer task the first question ends at the first full stop, and the constraint is sent as its own steer command after the first report draft. Give the run access only to the inputs.

## Experimental design

A is a direct answer from the same model. B gets an ordinary tool chain without its own quality controller. C is the research engine. D adds an independent review. E varies the user budget. Give the same material and writing space if the task allows it. If access to sources differs, show the difference next to the results. Compare first with frozen material, then with real search as a separate experiment. Randomise the evaluation order and mask the names of the systems. Repeat with chosen different seeds and record the spread and the task-specific differences. Do not exclude weak runs.

Branch the same saved research state at the moment when the researcher wants to continue or stop. The first writes immediately and the second carries out the proposed test. Compare whether an error was corrected, whether new essential information came, whether a correct conclusion was lost and what the extra work cost. Also assess the disappearance of old information caused by feedback.

## Metrics

- Coverage = fulfilled predefined criteria / applicable criteria.
- Citation accuracy = checked references that really support the claim / checked references. Coverage separately = supported essential factual claims / all essential factual claims.
- Harmful continuation = the number and share of answers that changed from right to wrong among comparable pairs. Also show those that changed from wrong to right.
- Retention = previously valid points still covered correctly / still applicable points handled correctly earlier.
- Show the time, costs, missed deadlines, successful and unclear job requests, source families and, separately, an assessment of the presentation. A zero denominator is not applicable. Assess the most important sources by hand. Do not generalise a small sample to other models.

## Real tests with an authorised budget

1. Run a real DeepSeek tool round and a Brave search all the way to reading the original page. Check the source passage that opens and compare with the service's usage information. A mere greeting or model list is not enough.
2. Do a naturally broad open study. Collect intermediate states at 10, 30, 60 and 120 minutes only if the run continues. Keep a result that completed early in the comparison. Do not prolong by waiting. The two-hour ability remains unconfirmed in practice if genuinely useful research does not last that long.
3. Run separately a constraint given during the work, a stop and a five-minute finish. Measure the receipt of the command and the actual publication. A long service call must not block the user's command. Also test the computer's sleep and recovery.
4. Archive the [review](../evidence/REVIEW_TEMPLATE.md) by version. On the basis of negative results make a correction and a repeat. Offline tests do not replace these.

## Benchmark bench (D51)

Real runs are measured with the [benchmark bench](../benchmarks/live/README.md). Of the design above it implements arms A, B and C:
- **A** is a direct answer from the same model.
- **B** is a simple search: the model formulates at most three searches, the same free databases return the hits, the first 12 are read with the application's own reader and the model writes the report in one call.
- **C** is Hexell through the real application.

A and B use the same service layer, model call, free-model pacing, database searches and page reader as C. The difference therefore comes only from the research engine.

- **Preregistration.** The questions, the key points and the key works named in advance are recorded in the file [kysymykset.json](../benchmarks/live/kysymykset.json). The user approves them, and `lukitse` stores the hash. A run refuses if the series has changed after locking. The identifiers of the key works are checked in registries before locking.
- **Development and test set.** Each has eight questions from four fields. Each has a false-premise question, a lack-of-evidence question and at least one question whose key evidence is from 2025 or later. Corrections are guided only by the development set. The test set is run only when a correction is finished.
- **Metrics:**
  - Coverage is assessed blind, without the name of the system and the methods section.
  - Support for claims is assessed with a seeded sample of 15 claims.
  - The existence of the sources is checked in registries.
  - Factual errors are classified as serious and minor.
  - Correction of a false premise is recorded.
  - In addition, costs, duration and completion are recorded.

  The confidence interval is calculated by resampling the questions, and repeats are averaged per question.
- **Where information is lost.** For each key work the test profile's library shows whether it was found in the search results, whether it was screened out, whether it was read, whether there are notes on it and whether it is in the report. A missing key point is assigned to the stage its key work last reached: search, screening, reading queue, reading or writing.
- **Costs.** The free model costs nothing. A paid model requires the user's permission and the option `--salli-maksu`. A failed run remains visible and is not silently repeated.
- **Limits.** The evaluator is a model unless recorded otherwise. The user therefore checks some of the claims themselves, and the agreement is reported. The result of one model is not generalised to other models.
