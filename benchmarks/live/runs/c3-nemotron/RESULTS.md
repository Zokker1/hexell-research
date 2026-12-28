# Results of the benchmark bench

Runs: c3-nemotron · question series 7ea8647aaae65231 · NOT LOCKED (draft)
In parentheses the 95 % confidence interval from resampling the questions (bootstrap, seed 20261226). Repeats are averaged per question.

Model: nvidia/nemotron-3.5-super-vl:free

## Development set

| Metric | C |
|---|---|
| Coverage | 71 % (62 %–79 %) · n=4 |
| Sampled claim gets full support | 72 % (54 %–90 %) · n=4 |
| Sampled claim not supported or source missing | 14 % (0 %–29 %) · n=4 |
| Sampled claims that could not be checked | 1.5 (0.0–3.0) · n=4 |
| Source found in a registry | 100 % (100 %–100 %) · n=4 |
| Sources | 11 (10–11) · n=4 |
| Serious errors in the report | 0.0 (0.0–0.0) · n=4 |
| Minor errors in the report | 2.5 (2.0–3.0) · n=4 |
| Key work in the report | 42 % (8 %–83 %) · n=4 |
| Cost $ | 0.000 (0.000–0.000) · n=4 |
| Duration min | 41 (35–50) · n=4 |
| Completed | 100 % (100 %–100 %) · n=4 |


## Where the missing key points were lost

Scores of the missing points divided according to the stage that the key work of the point last reached.

- C: search 3.0 (43 %); writing (source in the report, point missing) 1.5 (21 %); reading queue (side issue) 1.0 (14 %); reading queue 0.5 (7 %); reading (read failed) 0.5 (7 %); no key work 0.5 (7 %)

## Funnel of the key works

How far each key work named in advance got.

- C: in the report 3, not found 3, found 1, side issue 1, read failed 1

