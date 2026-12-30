# Places and Departures (Travel Times)

**Feature Branch**: `010-places-and-travel`

**Created**: 2026-12-29

**Status**: Implemented, desktop and live API validation pending

**Input**: User request: add Home and saved destinations, recurring travel plans with a default bicycle route and an optional car route, real-time/predicted travel time from the Google Routes API, and a dedicated UI that does not treat trips as tasks.

## Core decision: not a task

A **Task** is completable work that lives in Inbox/Planner, rolls over and counts toward capacity. A **Departure** is a recurring time-bound trip: "leave Home for Gym on Mon/Wed/Fri and be there by 18:00". It has no checkbox, no completion status and no task rollover. It gets its own tables, commands, view and reminders, while still appearing on Today as "Leave at …".

## User Scenarios & Testing

### User Story 1 - Home, places and recurring departures (Priority: P1)

The user sets a Home address and adds a destination (for example Gym). They add a recurring Departure: origin defaults to Home, destination is a saved place (or a new address typed inline), weekdays are selected, and "be there by" time is set. The route is **Bicycle by default**. The user can switch that departure to **Car** in the UI and the choice is saved. The app shows the leave time and opens Google Maps directions for the selected mode. Everything works offline with manually entered travel minutes.

**Why this priority**: This is the complete daily workflow without any API key or network dependency.

**Independent Test**: With no Google key configured, set Home, add Gym, add a Monday 18:00 departure with 20 manual bike minutes and a 5 minute buffer. Verify Places and Today show "Leave 17:35", the editor defaults to Bicycle, switching to Car uses the car estimate if present, and the Google Maps button opens the bicycle or driving directions URL.

**Acceptance Scenarios**:

1. **Given** no places exist, **When** the user saves Home, **Then** Home is the single default origin for new departures.
2. **Given** Home and Gym exist, **When** the user creates a departure without choosing a mode, **Then** the saved mode is `bicycle`.
3. **Given** a departure has a cached bicycle estimate of 20 minutes and buffer 5, **When** the next occurrence arrives at 18:00 local, **Then** the computed leave time is 17:35 local.
4. **Given** the user switches the departure from Bicycle to Car, **When** the car estimate is 12 minutes, **Then** the leave time becomes 17:43 and the Google Maps link uses driving directions.
5. **Given** a car estimate is missing for that route, **When** the user switches to Car, **Then** the UI keeps the mode change but marks the leave time as needing a car travel time and offers manual entry or refresh.
6. **Given** a bicycle estimate exists, **When** the Google Maps button is used, **Then** the browser/OS opens `https://www.google.com/maps/dir/?api=1&origin=…&destination=…&travelmode=bicycling` without any Dayboard API call.
7. **Given** no travel estimate exists, **When** viewing the departure, **Then** the UI shows "Set travel time" and no leave reminder is armed.

### User Story 2 - Manual and cached travel times (Priority: P1)

The user can enter travel minutes manually for each origin → destination pair and mode. Estimates are cached in SQLite so weekly recurrences reuse them without network calls. Updating an estimate immediately recalculates leave times and re-arms the single native timer.

**Why this priority**: Guarantees offline operation and a fallback when Google is unavailable or not configured.

**Independent Test**: Save manual 18 min bicycle and 10 min car estimates for Home → College; verify both persist, survive restart, appear in snapshots/exports, and drive leave times and Google Maps travel modes.

**Acceptance Scenarios**:

1. **Given** no estimate for a pair/mode, **When** the user saves a manual duration of 1–1440 minutes, **Then** it is stored with source `manual` and used by every matching departure occurrence.
2. **Given** a saved estimate, **When** the user updates it, **Then** the mutation and its audit event commit together and the next departure wakeup reflects the new leave time.

### User Story 3 - Opt-in Google Routes API (Priority: P2)

In Preferences → Travel the user enables Google Routes and saves their own Google Maps API key (including a Maps Demo Key). The key is stored in the OS credential store, never in SQLite, snapshots, exports, audit events or logs. With it enabled and a key present, a "Refresh time" action calls `computeRoutes` once for the selected pair and mode and caches the result. Failures leave the previous estimate untouched and show an actionable message.

**Why this priority**: Adds convenience and real traffic for car trips while keeping Dayboard local-first by default.

**Independent Test**: With a demo key configured, refresh Home → Gym for Bicycle and Car; verify bicycle sends `BICYCLE` without traffic options and car sends `DRIVE` with `TRAFFIC_AWARE`, the returned durations are cached with source/time, and disabling the opt-in or removing the key blocks all requests.

**Acceptance Scenarios**:

1. **Given** Google Routes is disabled (default) or no key is stored, **When** any refresh is attempted, **Then** no HTTP request is made and the UI explains how to enable it.
2. **Given** a valid key and opt-in, **When** the user refreshes a bicycle route, **Then** one `POST https://routes.googleapis.com/directions/v2:computeRoutes` is sent with `travelMode: "BICYCLE"`, no `routingPreference` and no `departureTime`, and the returned duration (rounded up to whole minutes) is cached.
3. **Given** a valid key and opt-in, **When** the user refreshes a car route, **Then** the request uses `travelMode: "DRIVE"` and `routingPreference: "TRAFFIC_AWARE"`; it adds a future `departureTime` when refreshing against an upcoming car departure (predicted traffic) and otherwise uses live traffic now.
4. **Given** Google returns 401/403, 429, no route, malformed JSON or a timeout, **When** refresh fails, **Then** the error is shown without the key and the existing cached estimate and reminders remain valid.
5. **Given** the API key field, **When** the key is saved, **Then** no command or snapshot ever returns the key, only whether one is present.

### User Story 4 - Leave-time reminders without polling (Priority: P2)

The existing single-timer loop arms a wakeup at each departure's leave time (arrival − travel − buffer) instead of at the arrival time. When it fires, the notification says to leave now and names the travel mode. Delivery is recorded per departure occurrence so it fires once per occurrence.

**Why this priority**: A travel time is only useful if Dayboard tells the user when to leave.

**Independent Test**: Create a departure due in the next minute with a 1 minute estimate and 0 buffer; verify the notification fires at leave time, once, and the next occurrence is armed only after the mutation/timer loop.

**Acceptance Scenarios**:

1. **Given** a departure with an estimate and reminders on, **When** occurrences are expanded, **Then** the wakeup is at `leave_utc = arrive_utc − (travel_min + buffer_min)`.
2. **Given** leave time falls on the previous local day, **When** Today is rendered, **Then** that departure appears in Today's leaving list even though its arrival date is tomorrow.
3. **Given** a departure has no estimate or reminders are off, **Then** no departure notification is armed for it.

### User Story 5 - Optional single pre-trip live refresh (Priority: P3)

For car departures only, the user can opt into "Refresh live traffic before I leave". Dayboard arms one refresh wakeup 15 minutes before the computed leave time, makes at most one live Google request for that occurrence, saves the updated cached estimate, and re-arms the final leave reminder at the recalculated time. Failure keeps the cached estimate.

**Why this priority**: Uses real-time traffic where it matters without polling or extra complexity in the main flow.

**Independent Test**: Enable the option, use a short-lead car departure and a controllable/mock adapter; verify exactly one refresh request and one recalculated leave reminder per occurrence, and that failed refreshes still deliver the cached leave reminder once.

**Acceptance Scenarios**:

1. **Given** live refresh is off (default), bicycle departure, no key, or no estimate, **Then** no refresh wakeup is armed.
2. **Given** the refresh wakeup fires, **When** it succeeds, **Then** the estimate is updated (audited) and the next calculated wakeup is the departure reminder at the new leave time.
3. **Given** the refresh fails or no key is available at wake time, **Then** the refresh is recorded as attempted for that occurrence and the cached-estimate leave reminder still fires once.

### Edge Cases

- Home is deleted or cleared while departures reference it: deletion is blocked with the referencing departures listed (dry-run supported).
- Origin and destination are the same place, or a zero/empty address: rejected with validation errors.
- Leave time crosses midnight or falls on the previous local day: computed in UTC from the resolved local arrival instant; Today includes it if either the arrival or leave local date is today.
- DST transitions: local arrival times are resolved with the same timezone rules as existing schedule occurrences; nonexistent/ambiguous times follow the schedule policy.
- Buffer 0–240 minutes; travel duration 1–1440 minutes; title/address/notes length limits; missing estimate is allowed but blocks leave time and reminders.
- Switching to Car when only a bicycle estimate exists keeps mode `car` and shows the missing-time state; switching back restores the bicycle leave time.
- Place address changes after an estimate was cached: the cached estimate is marked stale in the UI and scales with an explicit refresh; an in-flight refresh whose addresses changed is discarded rather than cached for the wrong address.
- API key invalid, API not enabled, demo-key daily limit reached, quota exceeded, offline, timeout, empty `routes`, malformed duration: no cache overwrite, no key leakage, retry stays manual.
- Export from an older version without travel fields imports cleanly (new collections default to empty). Key is never included in exports.

### Functional Requirements

- **FR-001**: Core MUST persist `places` (including at most one live Home), `departures` and per-pair/per-mode `travel_estimates` in SQLite with a migration, ULID IDs, UTC timestamps, soft deletion and atomic audit events.
- **FR-002**: `departures` MUST be a separate entity from tasks: no task status, completion, rollover, capacity count or Inbox/Completed membership.
- **FR-003**: New departures MUST default to `bicycle`; the UI MUST let the user switch a departure to `car` and persist it; Google Maps links MUST use `bicycling` by default and `driving` for car.
- **FR-004**: Leave time MUST be derived as `arrive_utc − (travel_min + buffer_min)` from the selected mode's estimate for the origin/destination pair, and be `None` when no estimate exists.
- **FR-005**: Origin MUST default to Home in the UI; destination MUST be a saved place or an address saved inline as a new place; origins other than Home MUST be selectable from saved places.
- **FR-006**: Estimates MUST be cacheable manually (source `manual`) or via the opt-in Google Routes adapter (source `google_routes`) with duration, optional static duration/distance, traffic basis, computed time and source; upserts MUST be audited.
- **FR-007**: Normal operation, including all planning, editing, leave-time calculation, reminders and Google Maps link opening, MUST make zero Dayboard network requests; Google Routes MUST be disabled by default and only used on explicit refresh, or the opt-in pre-trip refresh for car trips.
- **FR-008**: The API key MUST never be stored in SQLite, returned in snapshots/commands, written to exports/audit/logs or committed to Git. It is stored only in the OS credential store via the Tauri shell.
- **FR-009**: Google Routes calls MUST be made only from the Tauri shell using `computeRoutes` with a minimal field mask, timeout, no redirects, no retries and typed error mapping; bicycle requests omit `routingPreference` and `departureTime`; car requests use `TRAFFIC_AWARE`.
- **FR-010**: Reminders MUST use the existing rearm-one-timer model with no polling: leave notification at leave time, one delivery event per departure occurrence; optional car pre-trip refresh is a single attempt per occurrence 15 minutes before leave time and falls back to the cached estimate.
- **FR-011**: Routes/snapshots/export/import MUST include the new entities with backward-compatible defaults, and Markdown export SHOULD list departures.
- **FR-012**: UI MUST expose Places (Home + places + departures), a Today "Leaving" section, and Preferences → Travel (opt-in, write-only key field, key status, remove key) with keyboard access, visible focus, labels and status/alert messaging consistent with existing views.

### Key Entities

- **Place**: saved location with name, address, home flag, notes and timestamps.
- **Departure**: recurring trip with title, origin place, destination place, weekday mask, local arrive-by time, optional end time, travel mode (`bicycle` default / `car`), buffer minutes, remind flag, active flag and notes.
- **TravelEstimate**: cached travel time for `(origin_place_id, destination_place_id, mode)` with duration, optional static duration/distance, source, traffic basis, computed time and optional validity.
- **DepartureOccurrence**: derived (not stored) occurrence with local date, arrival UTC, optional leave UTC, mode, travel minutes and buffer.

### Measurable Outcomes

- **SC-001**: A user can configure Home, one destination and one recurring departure with manual times, and see the correct leave time on Today, in under 2 minutes without configuring a key.
- **SC-002**: With Google Routes disabled or no key, zero network requests are made by travel features; with it enabled, adding/editing departures makes zero requests and each manual refresh makes exactly one request per pair/mode.
- **SC-003**: Cached estimates make weekly recurrence require no further network requests; a car trip with live refresh on makes at most one automatic request per occurrence.
- **SC-004**: All core, adapter and UI tests pass, schemas regenerate, and workspace checks (`npm run check`, `lint`, `test`, `build`, `cargo fmt --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`) succeed.
- **SC-005**: Manual verification with the user's own Maps Demo Key succeeds for bicycle and car refreshes; no key material appears in `git status`, SQLite, exports or logs.

### Assumptions and Out of Scope

- v1 supports two travel modes only: Bicycle (default) and Car. Walking, transit, motorcycle (`TWO_WHEELER`) and multi-stop trips are out of scope.
- Addresses are entered as text; there is no autocomplete/geocoding UI in v1. Google Routes accepts address strings directly.
- Departures repeat weekly by weekday mask with no per-date exceptions or end date in v1; pause/delete is available.
- Google Maps directions open in the user's browser/OS handler; Dayboard does not embed a map or track location.
- Real-time location/GPS ("where am I now") is not used; origin is a saved place, defaulting to Home.
- A Maps Demo Key is supported through the same API key flow; its documented limit (100 requests/day per API) and lack of production guarantees are the user's responsibility. No key ships with Dayboard.

## US6 — Actionable reminders (P1)
Save several independent times for one reminder. When due, show a persistent desktop card even from the tray. Snooze one alert 5, 10, 30 or custom minutes or dismiss without completing a task. Restart restores outstanding alerts. AI Chat previews “Remind me to leave for the dentist tomorrow at 4 PM” locally in the configured timezone before approval.

From Places, users can open Travel preferences directly and save, replace or remove a personal key without editing any files.
