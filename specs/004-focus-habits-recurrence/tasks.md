# Tasks

- [x] T001 Add focus, habit, review, stats and export types; task recurrence field.
- [x] T002 Add migration 4 and persistence/audit helpers.
- [x] T003 Implement focus start/stop with actual-minute rollup.
- [x] T004 Implement habits, logs and derived streaks.
- [x] T005 Implement recurrence parsing and next-occurrence creation on completion.
- [x] T006 Implement daily review upsert and weekly/tag stats.
- [x] T007 Implement JSON/Markdown export, JSON import and SQLite backups.
- [x] T008 Add Tauri export/import commands and rolling startup backup.
- [x] T009 Add the Insights view and recurrence selector.
- [x] T010 Extend Rust/Svelte tests, regenerate schemas, run all checks and a native smoke flow, update docs.

## Manual acceptance still pending

- [ ] A001 Verify restoration into a clean data directory (import is additive; a dedicated restore flow is not implemented).
- [ ] A002 Audit export/backup size and timing on a large archive.

## Planner previews

- [x] T011 [US3] Add snapshot previews in crates/dayboard-core/src/lib.rs and model.rs and regenerate docs/schemas/response.json.
- [x] T012 [US3] Display previews and counts in src/App.svelte with src/lib/api.ts types.
- [x] T013 [US3] Test completion and display in crates/dayboard-core/tests/core.rs and src/App.test.ts.

## Review history

- [x] T014 [US4] Verify ordered history beyond the snapshot limit in `crates/dayboard-core/tests/core.rs` and browsing in `src/App.test.ts`.
- [x] T015 [US4] Expose read-only history in the core, desktop and bridge dispatchers, and update `docs/schemas/` and `src/lib/api.ts` contracts.
- [x] T016 [US4] Present dated notes and empty-state guidance in the Insights review panel in `src/App.svelte` and `src/style.css`.
