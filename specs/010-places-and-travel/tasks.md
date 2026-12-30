# Tasks: Places and Departures (Travel Times)

Tasks are ordered by dependency. `[P]` marks tasks that can be developed in parallel once their phase prerequisites exist. Track completion here as implementation lands; do not check a task until its tests pass.

## Phase A — Local-first core and UI (P1)

- [x] T001 [P1] Add `crates/dayboard-core/src/schema_v7.sql` (`places`, `departures`, `travel_estimates`, indexes/constraints) and register it after `schema_v6.sql` in `crates/dayboard-core/src/lib.rs`; verify fresh and v6→v7 migration tests.
- [x] T002 [P1] Add travel types and contract fields in `crates/dayboard-core/src/model.rs`: `TravelMode` (default `Bicycle`), `EstimateSource`, `TrafficBasis`, `Place`, `Departure`, `TravelEstimate`, `DepartureOccurrence`; add `google_routes_enabled`/`travel_live_refresh` defaults to `Settings`; extend `Snapshot`, `Command`, `Response`, `ExportBundle`, `WakeupKind` (`Departure`, `TravelRefresh`).
- [x] T003 [P1] Implement `crates/dayboard-core/src/travel.rs`: validation, live-place checks, single-Home transaction, place CRUD with dry-run/blockers/soft delete, departure CRUD, `SetDepartureMode`, estimate upsert, atomic audit events, and unit tests for validation/audit/rollback.
- [x] T004 [P1] Implement weekly occurrence expansion and derived leave times (`arrive_utc`, estimate lookup by mode, `leave_utc = arrive_utc − travel − buffer`, `None` when missing) with timezone/DST/pre-midnight leave handling; expose `today_departures`/`upcoming_departures` in snapshots; tests for bike default, car switch, missing car estimate, overnight leave, DST.
- [x] T005 [P1] Integrate travel commands into `Core::execute` and `snapshot` in `crates/dayboard-core/src/lib.rs`; add `ListPlaces`/`ListDepartures` to the Tauri read-command allowlist; update JSON/Markdown export and additive import with backward-compatible defaults; tests for export/import round trip and old export without travel fields.
- [x] T006 [P2] Extend `next_wakeup`, `reminder_delivered`/`mark_wakeup_delivered` handling, and wakeup text in `crates/dayboard-core/src/calendar.rs` for leave-time `Departure` wakeups (and P3 `TravelRefresh` candidate gating by settings/estimate/mode); tests for wakeup time, once-per-occurrence, no reminder without estimate, previous-day leave inclusion on Today.
- [x] T007 [P1] Extend `src/lib/api.ts` with travel TS types, command unions, snapshot/export fields and invoke wrappers; run `npm run schemas` and commit regenerated `docs/schemas/*.json`.
- [x] T008 [P1] Build `src/Places.svelte` home/places section: first-run Home prompt, Add/Edit/Delete place with blockers, manual Bike/Car estimate entry per Home→place (and arbitrary origin→destination in editor), stale hint after address edits.
- [x] T009 [P1] Build the departures section and editor in `src/Places.svelte`: origin select defaulting to Home, destination select or inline new place, weekdays, be-there-by/end time, **Bike selected by default on every new departure**, persisted Car toggle (`SetDepartureMode` + editor update), buffer/remind/notes, live "Leave HH:MM" preview, missing-estimate state, Google Maps button using current mode.
- [x] T010 [P1] Wire `Places` navigation and Today's "Leaving today" section in `src/App.svelte`: render `today_departures` independent of `today_occurrences`, show leave time/missing-time CTA/mode/Google Maps button, no countdown timers, and keep departures out of tasks/Inbox/Completed/capacity/Planner task grid.
- [x] T011 [P1] Add frontend tests (`src/App.test.ts` / `src/App.test.ts`) for Home-first flow, bike default, car toggle persisting and recomputing leave time, missing car estimate state, Maps link mode, manual estimate entry, Today leaving card; update existing test fixtures/mocks for new snapshot fields.

## Phase B — Opt-in Google Routes API (P2)

- [x] T012 [P2] Add shell-only credential storage (`src-tauri/src/routes.rs` + chosen crate in `src-tauri/Cargo.toml`) and Tauri commands `google_routes_status`, `set_google_routes_key`, `clear_google_routes_key`; ensure key is never returned/logged/stored in core and document platform store errors.
- [x] T013 [P2] Implement `src-tauri/src/routes.rs`: `computeRoutes` client with 10 s timeout, no redirects, no retries, minimal field mask, `X-Goog-Api-Key`; mode-specific request builders (Bicycle: `BICYCLE`, no `routingPreference`/`departureTime`; Car: `DRIVE` + `TRAFFIC_AWARE`, optional future `departureTime`); duration parsing/round-up; typed error mapping (auth/API, quota/429, no route, timeout/network, malformed); unit tests with pure request/response fixtures, no live key.
- [x] T014 [P2] Add idempotent `refresh_travel_estimate` and `open_maps_directions` Tauri commands in `src-tauri/src/main.rs`: enforce opt-in + key presence before request, drop core lock during HTTP, re-check addresses before caching via `SetTravelEstimate`, encode Maps URL (`bicycling`/`driving`) and open via existing `open_external`; never leak key in errors.
- [x] T015 [P2] Add Preferences → Travel UI in `src/App.svelte`: opt-in checkbox saved via `SaveSettings`, write-only password key input, Save/Remove key, key-present status from `google_routes_status`, privacy/quota text, P3 live-refresh checkbox; enable "Refresh time" actions in `Places.svelte` only when opt-in + key present, with loading/error states that preserve cached estimates.
- [x] T016 [P2] Update README with opt-in setup (Maps Demo Key/standard key, Routes API enablement, daily/monthly limits), privacy/network behavior, key storage and fallback manual times; verify no key/credential enters Git, SQLite, exports or audit events.

## Phase C — Optional pre-trip live refresh (P3)

- [x] T017 [P3] Handle `WakeupKind::TravelRefresh` in the `src-tauri/src/main.rs` timer loop: on due car occurrence with opt-in + key, make one live Car request, persist via `SetTravelEstimate`, always mark the refresh attempted, then let the loop re-arm the recalculated `Departure` reminder; handle missing key/failure without retrying or losing the cached reminder.
- [x] T018 [P3] Add tests for P3 gating and loop behavior (no refresh for bike/disabled/no estimate; one refresh per occurrence; success updates leave time; failure preserves cached estimate and delivers reminder once), plus quickstart validation of the live path if feasible.

## Phase D — Verification and docs

- [x] T019 Run all checks: `npm ci`, `npm run schemas`, `npm run check`, `npm run lint`, `npm test`, `npm run build`, `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`; fix all failures.
- [ ] T020 Manually validate the quickstart flow offline and with the user's own demo key; record observed results in `docs/validation.md` without including key material; confirm zero network with opt-in off and no polling in the wakeup loop.

- [x] T021 [US6] Implement durable alerts, multiple times and snooze actions in travel.rs and Reminders.svelte.
- [x] T022 [US6] Preview and confirm local chat reminders in Chat.svelte and test timezone parsing.

Automated verification uses fixture requests and cached estimate transitions. T020 remains open for native popup, OS credential, real network and live Google validation. See docs/validation.md. The implementation uses SaveDeparture for both create and update and the cached estimate timestamp is updated_at.

- [x] T023 Link Places to the Google Routes key controls and test credential management without a live key.
