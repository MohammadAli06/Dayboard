# Implementation Plan: Places and Departures (Travel Times)

**Branch**: `010-places-and-travel` | **Date**: 2026-12-29 | **Spec**: [spec.md](./spec.md)

**Input**: User request for recurring Home-based trips with a Google Maps travel time, default bicycle route, car toggle in the UI, and a UI that treats trips as their own concept rather than tasks.

## Summary

Add two first-class local entities in `dayboard-core`: **Place** (including a single Home) and **Departure** (a recurring weekly trip from an origin place, default Home, to a destination place, with an arrive-by time, weekday mask, buffer and travel mode). Departures are deliberately **not tasks** and not academic `ScheduleItem`s: they have no completion checkbox, rollover or capacity impact. Each departure's leave time is derived as `arrive_utc − (travel_min + buffer_min)` from a cached **TravelEstimate** keyed by `(origin, destination, mode)`.

The cached estimate is the local-first backbone. It can be entered manually (source `manual`) or refreshed on demand through an opt-in Google Routes API adapter in the Tauri shell (`computeRoutes`, source `google_routes`). **Bicycle is the default mode** (`travelMode: "BICYCLE"`); each departure can be switched to **Car** (`travelMode: "DRIVE"`, `TRAFFIC_AWARE`) in the UI. Google Maps direction links are plain URLs with no API key. Reminders reuse Dayboard's single-next-wakeup timer, firing at leave time instead of arrival time; an optional P3 pre-trip live refresh for car trips makes at most one live request per occurrence without polling. The API key lives only in the OS credential store via the Tauri shell and never enters SQLite, snapshots, exports, audit events or logs.

## Technical Context

**Language/Version**: Rust 1.90 (workspace), Svelte 5 + TypeScript 5.9, Tauri 2

**Primary Dependencies**: Existing `rusqlite` + `rusqlite_migration`, `serde`, `schemars`, `chrono`/`chrono-tz`, `reqwest` (Tauri shell), `tauri-plugin-notification`. New: a credential-store crate (for example `keyring`) in `src-tauri` only; no new frontend dependency.

**Storage**: SQLite migration `schema_v7.sql`; SQLite remains authoritative; no network dependency for normal operation.

**Testing**: `cargo test --workspace` (core integration tests in `crates/dayboard-core/tests/core.rs`), pure Rust unit tests for request building/response parsing in `src-tauri/src/routes.rs`, Vitest + Testing Library for UI, manual live check with the user's own demo key (never in CI).

**Target Platform**: Windows desktop (primary), existing macOS/Linux CI builds must keep compiling; OS credential store must be abstracted so CI does not require secrets.

**Project Type**: Tauri desktop app (Rust core library + Tauri shell + Svelte frontend).

**Performance Goals**: No polling; zero idle network; zero network in normal mode; one Google request per explicit refresh or optional pre-trip wakeup. UI updates only after mutations/snapshot refresh. Exact timings are measured during implementation, not assumed.

**Constraints**: Constitution local-first/no network in normal operation; single command layer in core; atomic writes + audit; ULID IDs; UTC storage + explicit IANA timezone; dry-run and soft deletion for destructive operations; keyboard/accessible UI; no personal data/credentials committed.

**Scale/Scope**: Personal planner scale: tens of places, tens of departures, hundreds of cached estimates; weekly recurrence indefinitely.

## Constitution Check

| Gate                                                                                                          | Plan                                                                                                                                                                                                                    | Status |
| ------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| Local first; no network/accounts/telemetry in normal operation                                                | All planning/reminders/manual estimates/Maps-link opening work offline. Google Routes is off by default, opt-in, user-key only, manual refresh or explicit pre-trip opt-in in the Tauri shell. Core stays network-free. | Pass   |
| One command layer; Rust owns validation/scheduling/persistence                                                | New core commands for places, departures, estimates; snapshot and export/import updated; Svelte only invokes commands. Network result is persisted through `SetTravelEstimate`, so validation/audit stay in core.       | Pass   |
| Durable/explainable; atomic mutations + append-only events; ULID, UTC, IANA timezone; dry-run + soft deletion | Every mutation uses a core transaction with an audit event; IDs ULID; timestamps UTC; occurrence expansion uses settings timezone; `DeletePlace`/`DeleteDeparture` take `dry_run` and soft-delete.                      | Pass   |
| Quiet and accessible                                                                                          | New `Places` view and forms use labels, focusable controls, `role="status"`/`role="alert"`, dark theme tokens.                                                                                                          | Pass   |
| Resource discipline; event-driven reminders, no idle polling                                                  | Existing single timer re-armed after mutations and midnight. Departure wakeups join `next_wakeup`; pre-trip refresh is one wakeup + one request per occurrence.                                                         | Pass   |
| Public by design; no personal data/required credentials                                                       | Key is user-provided, stored in OS credential store, never shipped/in DB/exports; README/docs updated.                                                                                                                  | Pass   |
| Spec before code; tracked tasks                                                                               | This plan, [spec.md](./spec.md), [data-model.md](./data-model.md), [research.md](./research.md), [quickstart.md](./quickstart.md) and [tasks.md](./tasks.md) accompany implementation.                                  | Pass   |

No constitution violations. Complexity is justified by the separate departure concept (the user explicitly asked not to model trips as tasks) and by keeping the network adapter out of core.

## Architecture

### 1. Core (`crates/dayboard-core`) — all business rules, zero network

- **`schema_v7.sql` + migration registration** in `lib.rs` (`M::up(include_str!("schema_v7.sql"))`).
  - `places`: saved locations; `is_home` with a partial unique index enforcing one live Home; soft delete.
  - `departures`: recurring trip rules; origin/destination foreign keys; weekday bitmask (same Monday-first convention as `schedule_items`); `arrive_time` local `HH:MM`; optional `end_time`; `mode` default `'bicycle'`; `buffer_min`; `remind`; `active`; notes; timestamps; soft delete.
  - `travel_estimates`: one row per `(origin_place_id, destination_place_id, mode)` with `duration_min`, `static_duration_min`, `distance_m`, `source` (`manual` | `google_routes`), `traffic` (`static` | `live` | `predicted` | `manual` | `unknown`), `computed_at`, optional `valid_until`, ULID id.
- **`model.rs`**: add `TravelMode { Bicycle, Car }` (`#[serde(rename_all = "snake_case")]`, `Default = Bicycle`), `Place`, `Departure`, `TravelEstimate`, `TravelEstimateSource`, `TrafficBasis`, `DepartureOccurrence`; add `Command`/`Response` variants; add optional `google_routes_enabled` and `travel_live_refresh` to `Settings` with `#[serde(default)]` (both false); extend `Snapshot` with `places`, `departures`, `travel_estimates`, `today_departures`, `upcoming_departures`; extend `ExportBundle` with `#[serde(default)]` place/departure/estimate vectors.
- **New `travel.rs`** (or `places.rs`): typed validation, CRUD, estimate upsert, weekly occurrence expansion, leave-time computation, next-wakeup candidate generation, and export/import helpers.
  - Validation: trimmed non-empty name/address/title with length caps, weekdays `1..=127`, `arrive_time` valid `HH:MM`, optional `end_time > arrive_time`, `buffer_min` 0–240, `duration_min` 1–1440, origin ≠ destination, live place references, single Home transaction (unset previous home + audit in the same transaction). Times are local wall-clock and resolved to UTC with `chrono-tz` using the same DST policy as existing schedule occurrences; invalid/nonexistent resolved times are rejected or skipped consistently with `schedule.rs`.
  - Occurrence expansion: for each live active departure, expand weekdays from `today` through `today + 7 days` in the user's timezone. For each occurrence: `arrive_utc`; look up the estimate for `(origin, destination, departure.mode)`; `travel_min = estimate.duration_min`; if present `leave_utc = arrive_utc − (travel_min + buffer_min)` else `None`. `today_departures` includes an occurrence if the local date of either its leave time or arrival time is today (covers overnight/previous-day leave), deduplicated by `(departure_id, date)`.
  - Leave times are **derived**, never persisted, so changing a mode, buffer, time, or estimate immediately changes every future occurrence.
  - `next_wakeup` adds candidates for departures with `remind && estimate present && leave_utc in the future`: `WakeupKind::Departure`, `at = leave_utc`, key `"{departure_id}:{date}"`, title containing destination, travel minutes and mode. P3 adds `WakeupKind::TravelRefresh` for car departures when `settings.google_routes_enabled && settings.travel_live_refresh && estimate present` at `leave_utc − 15 min`, keyed separately; core does not check key presence. `WakeupKind` gets `Departure` and `TravelRefresh`; `mark_wakeup_delivered` maps entities `departure` / `departure_refresh`; main loop handles refresh before notification. Existing one-timer architecture is unchanged; `core.execute` mutations already notify `changed` so the loop re-arms.
  - Deletion: `DeletePlace { id, dry_run }` blocks when the place is Home or referenced by any live departure (returning blockers); otherwise soft-delete. `DeleteDeparture { id, dry_run }` soft-deletes and audits. Estimates referencing deleted places remain hidden from live UI; re-creating is a new ULID.
- **Commands** (see [data-model.md](./data-model.md) for exact payloads):
  - Places: `ListPlaces`, `SavePlace { id?, name, address, is_home, notes }`, `DeletePlace { id, dry_run }`.
  - Departures: `ListDepartures`, `CreateDeparture { …, mode: Option<TravelMode> }`, `UpdateDeparture { …, mode }`, `SetDepartureMode { id, mode }`, `DeleteDeparture { id, dry_run }`.
  - Estimates: `SetTravelEstimate { origin_place_id, destination_place_id, mode, duration_min, static_duration_min?, distance_m?, source, traffic, valid_until? }`.
  - Route read commands in Tauri `dispatch`: add `ListPlaces`/`ListDepartures` to the `is_read` list so they do not re-arm timers/emit changes.
  - Estimate upsert is audited with entity `travel_estimate`; `DeletePlace` blockers are validated before mutation. All writes commit row changes + audit in one transaction.
- **Export/import**: include `places`, `departures`, `travel_estimates` in `ExportBundle`/`load_all_rows`/import (follow existing additive, skip-existing-ID behavior; `#[serde(default)]` keeps older exports valid). Markdown export gets a short "Departures" list. The API key is not a field in any bundle.

### 2. Tauri shell (`src-tauri`) — network, OS keychain, browser handoff

- **New `src-tauri/src/routes.rs`** (pure testable pieces + async client):
  - `compute_route(api_key, origin_address, destination_address, mode, departure_time: Option<DateTime<Utc>>) -> Result<RouteResult, RoutesError>`.
  - Shared request: `POST https://routes.googleapis.com/directions/v2:computeRoutes`, JSON body, headers `X-Goog-Api-Key: <key>`, `X-Goog-FieldMask: routes.duration,routes.staticDuration,routes.distanceMeters`. Client: existing `reqwest`, 10 s timeout, `redirect::Policy::none()`, no retries, no request/response logging.
  - **Bicycle (default)**: `{ "origin": { "address": … }, "destination": { "address": … }, "travelMode": "BICYCLE" }`. No `routingPreference` (the API rejects it for non-DRIVE/TWO_WHEELER), no `departureTime`. Duration is traffic-free; `traffic = static`.
  - **Car**: `travelMode: "DRIVE"`, `routingPreference: "TRAFFIC_AWARE"`; include `departureTime` only when refreshing against a known upcoming car occurrence (RFC 3339 in the future, derived from the next occurrence's leave estimate/arrival) → `traffic = predicted`; omit for a general refresh → live traffic now → `traffic = live`.
  - Parse `routes[0].duration`/`staticDuration` strings like `"123.4s"`, round seconds up to whole minutes so leave time is never early; `routes` empty → typed `NoRoute`. Error mapping: 400/401/403 → key/API/permission message, 429 → quota/demo-key limit message, timeout/transport → offline message, malformed → invalid response message. No error string includes the API key or full request headers.
- **New Tauri commands** (registered in `main.rs` `invoke_handler`):
  - `google_routes_status() -> { enabled, key_present }` (reads settings via core + key presence from credential store).
  - `set_google_routes_key(key: String) -> GoogleRoutesStatus`: trims/validates non-empty + max length, writes OS credential store (`dev.dayboard.desktop` / `google-routes-api-key`), never stores in core/SQLite; returns status only. `clear_google_routes_key()`.
  - `refresh_travel_estimate(origin_place_id, destination_place_id, mode, departure_id?: String) -> Response`: lock core only to read settings, places and (if given) the next occurrence context, then **drop the core lock during the network call**, call `compute_route`, re-lock core, re-validate place addresses unchanged (discard if edited in flight), execute `SetTravelEstimate` with the parsed result, return the updated snapshot/estimate. Disabled opt-in or missing key → error before any request. Audit stores minutes/distance/source/traffic, never the key or raw request headers.
  - `open_maps_directions(origin_place_id, destination_place_id, mode) -> Result<(), String>`: read addresses from core, build `https://www.google.com/maps/dir/?api=1&origin=<urlencoded>&destination=<urlencoded>&travelmode=bicycling|driving`, call existing `open_external`. No key/network from Dayboard.
- **Opt-in setting**: Preferences save `google_routes_enabled` and `travel_live_refresh` through existing `SaveSettings` (core audit). The key is managed only by the Tauri commands above and is not part of `Settings`.
- **Wakeup loop** (`main.rs`): extend the `WakeupKind` title match. For `WakeupKind::Departure` use the existing notification path ("Leave now for …"). For `WakeupKind::TravelRefresh` (P3): outside the core lock, if opt-in + key are present, call `compute_route` with live traffic (no `departureTime`) for the departure's pair/mode; on success persist via `SetTravelEstimate`; on failure or missing key leave the cache untouched. Always mark the refresh wakeup delivered/attempted via a core method so only one attempt happens per occurrence, then continue the loop, which recalculates and arms the final departure reminder. No polling, no new timer.
- **Keyring dependency**: add a credential-store crate to `src-tauri/Cargo.toml` only (e.g. `keyring` with platform-native backends). Because Linux CI may lack a desktop secret service, isolate all credential-store access behind a small `key_store` module with clear errors ("Could not access system credential store"); the rest of the app and tests compile without a key. Verify workspace builds on all three CI targets; if a platform backend is unavailable, surface the error in Preferences rather than silently falling back to SQLite.

### 3. Frontend (`src/`) — places, departures, mode toggle, key management

- **New `src/Places.svelte`** (view label "Places"):
  - **Home & Places section**: first-run empty state "Set your Home address"; Home card with Edit; list of saved places with address and cached Home → place times for Bike and Car; Add place inline; edit/delete (delete shows blockers/dry-run outcome). Cached estimate actions per pair/mode: manual minutes input and (only when `google_routes_status` says enabled + key present) "Refresh time" with loading state; display source/time/traffic basis; show stale hint when place address changed after `computed_at`.
  - **Departures section**: list sorted by next leave/arrival; each card shows title, `Origin → Destination`, weekdays, "Be there 18:00", computed "Leave 17:35", travel mode segmented control **Bike (default) / Car**, buffer, and "Open in Google Maps" (uses current mode). Pause/active toggle and edit/delete. Missing estimate shows "Travel time needed for Bike/Car" with inline manual input and refresh action.
  - **Departure editor** (inline panel or modal): Start = origin place select, **default Home**; Destination = existing place select or "+ New place" name/address; Title auto-filled from destination; weekday toggles Mon–Sun; "Be there by" time input; optional end time; **Travel mode segmented control with Bike selected by default on every new departure**; buffer minutes (default 5); remind checkbox; notes. Live preview line "Leave 17:35 — 18 min bike + 5 min buffer" recalculated from snapshot estimates. Saving calls `CreateDeparture`/`UpdateDeparture`; validation errors keep form input.
  - **Mode switching**: toggling on a list card calls `SetDepartureMode { id, mode }`; editor saves mode via update. Switching to Car never changes the mode back automatically; if no car estimate exists, leave time shows the missing-time state and Today card links to Places. New departures always default to Bike.
- **`src/App.svelte`**:
  - Add "Places" to the navigation items and render `<Places … />` when active (hidden views pattern matching `Chat`). Pass `snapshot`, `run`/api helper and refresh callbacks; keep keyboard shortcuts out of form inputs as existing views do.
  - **Today "Leaving today" section**: render `snapshot.today_departures` even when `today_occurrences` is empty; each card shows destination, leave time (or "Set travel time"), mode label, travel + buffer, and Google Maps button. No countdown timer/interval. Must not enter task lists, capacity, Inbox/Completed, or the Planner task grid.
  - **Preferences → Travel** section: nav button "Travel" in the preferences sections `['General','Providers','Travel','Bridge','About']`; opt-in checkbox "Use Google Routes to calculate travel times" (bound to `preferences.google_routes_enabled`), password-type write-only key input with "Save key"/"Remove key", status "Key saved in system credential store"/"No key saved", a client-side local `googleRoutesKeyPresent` state refreshed through `invoke('google_routes_status')` (not part of snapshot), privacy text ("Only origin/destination addresses, mode and departure time are sent to Google when you refresh or enable pre-trip refresh"), and P3 checkbox "Refresh car traffic shortly before I leave". Never echo the key after save; clear the input after successful save.
  - Existing `open` helper / `@tauri-apps/api/core` `invoke` wrappers in `src/lib/api.ts`: add types for new entities, new `Command` variants, new snapshot fields, Tauri command wrappers (`googleRoutesStatus`, `setGoogleRoutesKey`, `clearGoogleRoutesKey`, `refreshTravelEstimate`, `openMapsDirections`). Regenerate `docs/schemas/*.json` via `npm run schemas`; update hand-written TS types in `src/lib/api.ts`.
- **Styling**: reuse existing CSS variables/classes in `App.svelte` and scoped styles in `Places.svelte`; responsive grid for weekday toggles and mode segmented control; visible focus; proper button types and labels.

## Google Routes API Contract

```http
POST https://routes.googleapis.com/directions/v2:computeRoutes
Content-Type: application/json
X-Goog-Api-Key: <user key from OS credential store>
X-Goog-FieldMask: routes.duration,routes.staticDuration,routes.distanceMeters
```

Bicycle (default; `traffic = static`):

```json
{
  "origin": { "address": "Home address" },
  "destination": { "address": "Gym address" },
  "travelMode": "BICYCLE"
}
```

Car (`traffic = predicted` with future `departureTime`, else `live`):

```json
{
  "origin": { "address": "Home address" },
  "destination": { "address": "Gym address" },
  "travelMode": "DRIVE",
  "routingPreference": "TRAFFIC_AWARE",
  "departureTime": "2026-12-29T12:30:00Z"
}
```

- The Maps Demo Key works with `computeRoutes` through the same header; its documented demo limit is 100 requests/day per API. Standard billed keys have monthly no-cost caps (Essentials higher than Pro; `TRAFFIC_AWARE` is Pro). The app does not distinguish key types.
- No Places/Geocoding call is needed: address strings are accepted directly as waypoints.
- `duration`/`staticDuration` are protobuf duration strings (e.g. `"123s"`); parse, round up to minutes, cache in `travel_estimates`.
- Never log the key or raw headers; error text is user-facing, mapped by status class.

## Leave Time and Reminder Flow

1. User saves a departure. Mode defaults to `bicycle`; core validates and stores it (audit).
2. Snapshot/occurrence expansion computes `arrive_utc` from local `arrive_time` and timezone, looks up the estimate for `(origin, destination, mode)`, and derives `leave_utc = arrive_utc − (travel_min + buffer_min)`.
3. `next_wakeup` includes the earliest departure wakeup among tasks/schedule/exams. The Tauri loop's single timer sleeps until it, or wakes on mutation/midnight.
4. At leave time, notification body: "Leave now for {title} — {travel_min} min by {Bike|Car}, arrive by {local time}". Delivery is recorded once per `departure_id:date`.
5. Optional P3 car live refresh: an earlier `TravelRefresh` wakeup fires 15 minutes before leave time, makes one live request, updates the estimate (audit), marks the refresh attempted, and the loop re-arms the final departure reminder at the recalculated leave time. Failure/missing key keeps the cached estimate and the final reminder still fires.
6. No timer runs while idle beyond the single next wakeup; no polling and no intervals.

## Project Structure

### Documentation (this feature)

```text
specs/010-places-and-travel/
├── spec.md
├── plan.md          # this file
├── data-model.md
├── research.md
├── quickstart.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/dayboard-core/
├── src/schema_v7.sql            # new tables/indexes
├── src/model.rs                 # types, commands, responses, snapshot, export bundle
├── src/travel.rs                # places, departures, estimates, occurrences, wakeup candidates
├── src/lib.rs                   # migration registration, execute routing, snapshot, export/import
├── src/calendar.rs              # next_wakeup / WakeupKind / reminder delivery hooks
└── tests/core.rs                # core integration tests (plus pure unit tests in travel.rs)

src-tauri/
├── Cargo.toml                   # credential-store crate (shell only)
├── src/routes.rs                # computeRoutes request/response/error mapping + pure tests
├── src/key_store.rs             # OS credential store wrapper
└── src/main.rs                  # commands, wakeup loop branch, open maps, key status

src/
├── Places.svelte                # new view: places, departures, editor, estimates
├── App.svelte                   # nav, Today leaving section, Preferences Travel
├── lib/api.ts                   # new types, command variants, invoke wrappers
└── App.test.ts / Places.test.ts # UI tests (existing test setup)

docs/schemas/*.json              # regenerated via `npm run schemas`
README.md                        # optional travel setup/privacy note
```

**Structure Decision**: Keep all business rules and persistence in `dayboard-core/src/travel.rs` (network-free), put Google HTTP + OS credential store + URL opening in `src-tauri` (existing pattern for optional shell integrations), and add a dedicated `Places.svelte` view while `App.svelte` owns navigation, Today and Preferences. This preserves the existing command/response architecture and prevents travel code from bloating `App.svelte`.

## Phased Delivery

1. **Phase A — Local-first core and UI (P1)**: schema v7; place/departure/estimate models and commands; manual estimates; occurrences/leave times; snapshot/export/import; Places view + departure editor + Today leaving section; Google Maps links; leave-time reminders. Ship usable offline with Bike default and Car toggle.
2. **Phase B — Opt-in Google Routes (P2)**: `routes.rs`, key store, Preferences Travel, manual refresh command/cache, error mapping, schema regeneration, adapter unit tests + manual demo-key validation.
3. **Phase C — Optional live pre-trip refresh (P3)**: settings toggle, `TravelRefresh` wakeup, single-attempt loop branch, fallback behavior and tests.
4. **Phase D — Verification/hardening**: export/import backward compatibility, migration from v6, accessibility, README/privacy note, full workspace checks, optional Windows smoke test.

## Risks and Mitigations

- **Credential-store platform differences**: isolate in `key_store.rs`; surface clear errors; no silent DB fallback; verify Windows/macOS/Linux CI builds. Manual key flow requires desktop secret service on Linux.
- **Bicycling vs driving API differences**: `routingPreference` is only valid for `DRIVE`/`TWO_WHEELER`; omit it for `BICYCLE` and keep request builders mode-specific with unit tests. `BICYCLE` is not the motorized `TWO_WHEELER` enterprise mode.
- **Demo key limits**: 100 requests/day; cache-first and manual refresh keep usage tiny; 429 errors map to a clear "daily limit/quota reached, try later or enter minutes manually" message.
- **Scope creep from "task-like" UI**: enforce separate types/tables/routes; explicitly exclude departures from capacity, task completion and recurrence rollover.
- **Wakeup races**: all wakeup changes happen through core mutations that notify `changed`; refresh attempt mark prevents repeat notifications per occurrence; lock is never held across network or notification calls.
- **No false performance claims**: record only functional outcomes; do not claim latency/platform acceptance until measured.

## Complexity Tracking

No constitution violations to justify. The only added complexity is a separate departure domain and a shell-side network adapter, both required by the requested behavior and consistent with `007-ai-chat`/`009-about` patterns.

## US6 implementation
Use typed JSON rows with SQLite uniqueness indexes following project conventions. Store pending alerts and snoozes in the same migration. Use a dedicated Tauri window with event-driven refresh. Parse explicit reminder chat requests in core before any provider call. Use a single save operation for creating and updating departures.

## Implementation notes

The implemented contracts are in the generated command and response schemas. SaveDeparture accepts an optional ID. PreviewDeparture computes a local editor preview through core. The shell keeps credential access and Routes requests together in routes.rs. The Windows adapter uses Credential Manager. Platforms without this adapter retain manual times and Maps. A refresh event records the attempt before HTTP and the normal timer stays armed while the request runs. Trips can deliver up to two hours late after a sleep, provided the arrival day is still in the expansion window.

Bind the credential presence flag across Places and Travel preferences. Keep the input local to TravelSettings and send its value only to the native credential setter.
