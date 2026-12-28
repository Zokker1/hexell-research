# Tool registry

Implement a directory from which the model at first gets only the allowed names and short descriptions. tools.search finds by purpose and tools.describe returns the selected schema. The form and the model calls use the same registry. The host grants a restricted authorisation bound to the job request only after checking the parameters.

A tool description contains the name, version, input and result schema, locality, network ranges, file permission, pricing method, cancellation support, paging, cache condition and the reason for availability. Keep installed, configured, tested and unavailable separate. The user interface shows the reason. A name alone does not demonstrate an implemented interface.

## Delivery matrix

Each connector mentioned needs request construction, a normalised response, a genuine error path and a dated protocol test. A service-specific key or licence may prevent use. In that case show the missing prerequisite and leave the live receipt open. Do not circumvent terms of use or sign-in.

| Card | Tools and result |
|---|---|
| T09 web | Brave Search or Tavily, HTTP reader, article extraction, links, sitemap, RSS, Wayback availability and page comparison. The result is a permitted page version, date, locator, type and possible gaps. |
| T15 files | PyMuPDF or a PDF reader with a suitable licence, Docling, OCR, office documents, EPUB, CSV, JSON, Markdown, images. The locator is a page and area, a slide, a table and cell or a text range. |
| T16 science | OpenAlex for citations, Crossref and its Retraction Watch data, Semantic Scholar, arXiv, PubMed, Europe PMC, Unpaywall, DataCite and Zenodo. Distinguish citing, support by the source, a correction and retraction information. |
| T17 data | StatFin/PxWeb, Eurostat, World Bank, OECD, FRED, Our World in Data, Avoindata.fi, Hugging Face Datasets and Kaggle. Keep metadata search and data download separate. |
| T17 market | GitHub repositories, releases, issues and PRs, npm, PyPI, Hacker News, Stack Exchange and an authorised Reddit interface. Pricing pages and changes through the web tool. |
| T18–19 compute | Isolated Python, NumPy, SciPy, SymPy, pandas, Matplotlib, DuckDB, mpmath and Pint. Implement creating, running, repeating and comparing an experiment. |
| T19 optional analysis packages | NetworkX, OR-Tools, statsmodels, scikit-learn, SimPy, Z3, Lean 4 and SageMath as separate capabilities. Detect the version and run a real example experiment for an installed package. An incompatible environment is marked open. |
| T20 browser | Playwright only if the ordinary reader is not enough. Isolated context, restricted browsing and a screenshot. |
| T20 MCP | Restricted client, approval of the server and tools, listing, description, call, cancellation and timeout. |

## Choosing the work

Use the original statistics directly when the user asks for a number. Before the data, fetch the variables, units, period and revision. Do not hand the whole dataset to the model if a local bounded calculation is enough. In research publications follow citations in both directions according to their effect on the decision and break cycles on the basis of identity. In market research keep identifiers and summaries and avoid personal data.

Check the terms of [Brave](https://brave.com/search/api/) or [Tavily](https://docs.tavily.com) before permanent storage. Storing search responses is off by default. Fetch the original source on its own terms. Prevent automatic archiving of full text when permission is missing. The disappearance of a source leaves the check status visible. Read paged material with a continuation identifier. The same identifier repeating is an error. Show the real coverage.

In documents the separate states are found, extracted, analysed, checked and error. Count unique areas, not summed repetitions. OCR uncertainty and missing text are visible in the reference. Send an image only to an allowed profile capable of it.

The internal research registry offers the operations objective.add, hypothesis.compare, evidence.link, conflict.open, assumption.track, gap.review, experiment.replay, branch.merge, citation.check and report.patch. These are actions validated by the host. The model must not change the billing, permission or evidence registry directly.
