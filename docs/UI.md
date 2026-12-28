# Design of the Windows workspace

The aim is to understand at a glance what the researcher is doing, what has changed and how to make the work stop. All interface texts, errors and keyboard instructions are in Finnish and English according to the user's choice (D36). The name is Hexell Research. Use an own typographic mark and a consistent set of line icons.

## Main layout

~~~text
┌ Hexell Research   /   Demand study                    ● Researching 37 min ┐
│ + New study       │ Study      Report     Map      Experiments│ Sources 18 │
│                   │                                        │               │
│ Search library    │ What changed last?                     │ Statistics Fin│
│ Today             │ New material changes the estimate…     │ table · year  │
│  Demand study     │                                        │               │
│  Model comparison │ Open questions                         │ Selected point│
│                   │  ✓ Description of the problem          │ Page 8, row 3 │
│ Earlier           │  ◉ Willingness to pay                  │               │
│                   │                                        │ Supports claim│
│                   │ Events            Show interim report  │ Open original │
│ Tools             │ Give a further instruction…      Send  │ Costs, limits │
│ Settings          │ Pause   Stop now   Finish in 5 min ▾                   │
└───────────────────┴────────────────────────────────────────────────────────┘
~~~

Use an 8 px rhythm, a 24 px workspace margin, a 224–264 px library and a 320–420 px source panel. The most important content in the middle, reading width about 75 characters. Below 1180 px the sources open as a drawer, below 940 px the library shrinks. The controls stay visible also on a long page and when enlarged. Avoid overlapping panels and horizontal scrolling of the whole page.

Use the system font Segoe UI, 15–16 px body text and 24–28 px headings. Tabular figures for costs, times and tables. Light background #F5F7FA, surface #FFFFFF, text #182433, accent #085E63. Dark background #10151D, surface #192230, text #EDF3F7, accent #6CE3CF. Also check the secondary text and the selected row. Distinguish a state with an icon and text. Short 120–180 ms transitions; respect the user's reduced motion setting.

## User paths

1. **New study**. A large task field, attachments and source restriction. Profile, automatic/open/deadline, cost cap and search quota. Show the recipients and whether it costs money before the start. No mandatory choice about Python, the number of agents or research rounds.
2. **Study**. Show the latest significant finding, the next item to investigate, the state, sources, costs, active and elapsed time. No invented percentage or streaming of thoughts. Events can be filtered. Do not move the reader down while they are looking at older events.
3. **Control**. Enter sends a refinement, Shift+Enter makes a line break. Show received and applied separately. Pause changes to a Resume button. Stop now is separate from finishing. In the Finish menu: now, 2, 5, 15 min and a custom time. Show the real deadline, the time left and the latest saved report. If the proposal or selected experiments have not been made yet, ask for confirmation before finishing and tell what will be left out of the report (D38). The report of a study that ended before the summary has a button that writes the report to the end without new searches (D61).
4. **Map**. React Flow or a similar view of the objectives and dependencies. From a node to inspection. Offer an equivalent tree list for the keyboard. No forced browsing through the whole network.
5. **Report and evidence**. Select a claim and open beside it the source passage, version, check status and counter-evidence. Show the draft, the difference from an older version, gaps, export and copying. Long formulas and tables scroll in their own area.
6. **Experiments**. Inputs, isolation status, run duration, result, chart and repeat. A text equivalent for the chart. Distinguish the plan from the experiment carried out.
7. **Library**. Search, date, state, continuing and ownership. In the settings: model profiles, access rights, prices, tools, theme and local storage. Deletion requires a confirmation that names the target.

## Checking

T06 and T21 use synthetic material. Check at least 1280×720 and 1920×1080, light and dark, 100 % and 150 % scaling and one 200 % text test. Check the empty, running, network error, permission missing, interrupted, finishing, partial and complete states. Use Playwright for testing the browser surface, and Windows UI Automation or a working WebView2 driver for the test of the real window. Check that the refinement text is preserved, tab order, focus, at least 4.5:1 body text contrast and the screen reader's state announcements. Save the images and the reviewer's observations separately.
