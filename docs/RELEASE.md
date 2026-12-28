# Handing over the Windows version

A development version, a tested package and a released product are different things. The default is local delivery. Do not publish to GitHub, send reports or sign in the user's name without authorisation.

## Before handover

- Check the supported Windows version and architecture, WebView2, installation paths, resources, access rights and protection settings. Record the tested Windows build. Test a clean user profile and a path with spaces and Finnish letters.
- Lock the dependencies and check the licences, runtime distribution, findings of the vulnerability report, and the origin of own and third-party code. The distribution terms of PyMuPDF and other packages must be assessed before choosing them. Do not bundle the developer's own material, keys, test servers or research folders.
- Produce an NSIS or MSI package. In a separate Windows trial profile test installation, start without keys, the local demo, configuring connections, pause, recovery, export, upgrade, restoring a backup and removal. Do not delete the user's data by default. Do not claim that an unsigned package is signed.
- Make a quick guide in Finnish, troubleshooting, a description of privacy and access rights, prices and unknown costs, recovery and a list of known limitations. Tell when material leaves the device.
- Implement the T24 tests and finally run `python scripts/gate.py verify`. Keep the package and its checksum in the receipt's attachment or in a checked local distribution folder. Do not change the sources after this without a repeat.

## Order of T24 without a circular dependency

After T23, prepare a clean disposable Windows environment and a locked packaging tool cache. For the upgrade test of the first version, build a separate installation package of a lower version with the oldest supported test schema and a synthetic library. Keep the version difference in a separate build copy. Do not edit the gate's input files during the test. Save the checksums and observations of both packages in their own attachments.

The test_handoff of T24 may read the receipts of the previous cards, the static feature list shipped with the version and existing live results. It does not call the verify command or require the T24 receipt that is still unfinished. The gate records the external tests as NOT_RUN when necessary. Only after run T24 is verify run, after which the reviewer completes the local release assessment. Do not require a user guide to be added to the source tree to contain its own future checksum.

## Release assessment

Make a version-specific matrix in the evidence/live folder. The rows are all the model services, tool connectors, document formats, computation abilities, the user interface, recovery, security, Windows installation, user controls and a long research run. The columns are implemented, offline, live or real local test, latest time, version, receipt path and gap. Mark an untested item NOT_RUN and a missing prerequisite BLOCKED.

A critical data leak, bypass of isolation, a double charge, a lost study, false acceptance of completion or a broken stop prevents release readiness. Untested add-ons are not advertised as working. Acceptance of the full goal also requires the [real tests](EVALUATION.md) and a human check of the user interface. If permissions are missing, hand over a limited test version and name precisely the claims that remained unverified. The version history of the application also keeps the migration path and a working return to an earlier version and its database backup.
