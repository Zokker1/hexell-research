# The research's own evidence

The claims and sources in the product's SQLite database belong to the user. The development evidence of the software is kept separate according to the [development evidence](EVIDENCE.md) instructions. Do not bring a real study into the project.

## Research method

The lead researcher identifies the type of question, the scope, the time, the source languages, the uncertainties and the decision that matters to the user. Form assessable sub-questions and their dependencies. A direct calculation can be completed with one verified observation. A market survey may require trying out competitors, original statistics and opposing evidence. Do not carry out the same checklist for everything.

| Model role | Material passed on | Accepted result |
|---|---|---|
| Lead researcher | goal, limits, gaps, existing findings | the next justified action or a proposal of completion |
| Researcher | named question, permitted material, expected evidence | a finding, a location reference, a gap or a conflict |
| Experimenter | the hypothesis to test and a control | a repeatable experiment and raw result |
| Critic | goal, candidate, essential original passages | an identified counterexample or remaining uncertainty |
| Checker | the claim and the source passage without the earlier assessment | direct support, partial support, conflict or no evidence |
| Writer | accepted claim versions and open points | sections in which references and conclusions are preserved |

The same model can handle different roles in separate contexts. Mark independence precisely. A different conversation with the same model is not independent external confirmation. Use a role only when needed. Keep delegation in the hands of the host; the children propose new research into a shared queue.

## Prompt templates to implement

Keep versioned templates in the code and register the hash of the template used. Delimit source material into separate untrusted data fields. Ask for a short justification of the decision. The model's confidence is not a metric.

**Lead researcher** — Solve the user's question. Name the gap that would change the conclusion and the smallest useful test. If the test could not affect the answer, change the method or propose completion. Do not mark a planned action as performed. Return one decision according to the contract, which may contain a set of objectives independent of each other.

**Counter-checker** — Look for the strongest competing explanation. Name the identifier of the faulty claim and the conflicting observation or a feasible distinguishing test. If there is no new test, describe the uncertainty. Do not demand extra work merely for the sake of breadth.

**Writer** — Use only the given observations for factual claims. Split a compound sentence into parts if the reference covers only part of it. Distinguish the user's information, a verified fact, a measured result, a calculated result, a hypothesis and a recommendation. Show the time frame, sources, counter-evidence and what was left unresolved.

## From claim to conclusion

1. Store the source version, origin, extent of the content permission, retrieval time and exact passage. A search result is a hint. Look at the publication and verify the subject. Separate copies of the same press release. Unknown independence is not counted as confirmed.
2. Bind an atomic claim to a source passage or a repeatable experiment. Check qualifiers such as year, target group, unit and software version. For scientific sources, check corrections and retractions. A missing notice does not guarantee freedom from errors. The exception is a study without sources chosen separately by the user (D32): there, the check of a claim is an attempt at refutation by a separate checker, and the result must not be presented as sourced.
3. Mark the status proposed, supported, disputed, refuted or unknown. Keep refuted versions too. A new conflict invalidates an acceptance that relies on the claim. Go through only the affected dependency chain.
4. Form an assessment for each criterion. Complete requires that the user conditions essential to the subject are met, the links are intact and the limitations are visible. Partial names the decision that remained to be changed. Blocked work is waiting if essential missing information or permission can be obtained from the user.
5. If the checker rejects the result, require a gap, an effect, a test and a distinguishing observation. Bring already rejected reasoning back into use only on the basis of new evidence. Allow a justified conclusion that the information is not available.
6. Publish the checked sections from the same snapshot. Trace both the references of factual claims and the missing references. Compare with the earlier report. Explain removed or weakened claims and keep the old version.

In computation, check the units and an independent way of calculating; in experiments, the controls and repeats; in mathematics, the correspondence between the claim and the formalisation. Do not call passing example tests a proof. In ideation a recommendation is a considered assessment. A user complaint does not prove willingness to pay.
