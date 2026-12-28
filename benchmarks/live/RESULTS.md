# Quality measurements so far

These are early results from a small sample. They show where Hexell is strong and weak. They do not prove that it is better than other tools.

## Direct answer compared with Hexell, 25 December 2026

**Setup.** Four questions: vitamin D and respiratory infections, GLP-1 medicines, long context in language models, and microplastics. The questions, the key points and the grading method were written down before the first run. Both sides used `deepseek-flash`. Hexell ran in Custom mode at Brief depth with the free databases on and web search off. There was one run per question.

| | Direct answer | Hexell, first run | Hexell, second run |
|---|---|---|---|
| Sampled claims fully supported | 17/32 | 25/32 | 24/32 |
| Claims not supported, or source missing | 4 | 2 | 0 |
| Key points covered | 20.5/24 | 18/24 | 19/24 |
| Factual errors (serious) | 9 (6) | 4 (3) | 3 (0) |
| Cost of four answers | $0.09 | $1.72 | $1.70 |

A direct answer took 1.5–2.5 minutes, and a Hexell study in the first run took 17–38 minutes.

The second run came after a search fix. In the first run OpenAlex refused 96 of 100 searches, and Europe PMC returned the newest papers first, so older central studies were missing. After the fix five of eight central works were read, compared with none before. Part of that change is variation between runs.

## Free model, 26 December 2026

The same four questions with `nvidia/nemotron-3.5-super-vl:free` through OpenRouter, at no cost:

- 40 of the 54 claims that could be checked were fully supported.
- 17 of 24 key points were covered.
- There were ten minor errors and no serious ones.
- All the listed sources exist. Some citations pointed to the wrong one, and internal markers leaked into the text.

The reports and the grading are in [ajot/c3-nemotron](ajot/c3-nemotron/TULOKSET.md). The reports and the grading notes are kept in Finnish, as they were recorded.

## Limitations

- Four questions and one run each is too little to estimate variation.
- The grading was done by an AI assistant that knew which system wrote which answer. No person has yet done a blind reading.
- Some sources were available only as abstracts.
- Web search was off, so these results say nothing about studies that use it.
- The collected notes behind these runs are not in this repository, because they quote many publications. For the DeepSeek comparison, the reports are missing too.

## Next

A set of 16 questions is locked in [kysymykset.json](kysymykset.json), with a direct answer and a simple search as baselines. The first full run stalled and the cause is not yet known, so there are no results from it. The questions are in Finnish, and they are not translated because the lock is a hash of the file. See the [benchmark guide](README.md).
