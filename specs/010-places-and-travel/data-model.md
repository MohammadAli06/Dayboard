# Data Model: Places and Departures

Migration: `crates/dayboard-core/src/schema_v7.sql`, registered after `schema_v6.sql` in `Core::open`. Fresh DBs and v6 upgrades both apply it. No task rows or `schedule_items` rows are modified.

## Implemented storage and contracts

The SQL and separate create/update commands below describe the initial design. Migration v7 uses the repository's id/data/deleted pattern with unique SQLite expression indexes. SaveDeparture creates or updates by optional id. TravelEstimate uses updated_at as the computed timestamp. Routes credentials are shell only. Manual estimates use SetTravelEstimate. The native adapter calls core.cache_estimate with validated provider metadata. Reminders contain id, title, at, optional task_id, pending, created_at, updated_at and deleted_at. Each time has a separate row. Delivery marks it pending, snooze changes at and clears pending, and dismiss soft deletes. ParseReminder only previews. CreateReminders accepts local times in settings.timezone. See docs/schemas for exact payloads.

## Tables (initial proposal)

```sql
CREATE TABLE places(
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  address TEXT NOT NULL,
  is_home INTEGER NOT NULL DEFAULT 0 CHECK(is_home IN (0,1)),
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX places_single_home ON places(is_home) WHERE is_home=1 AND deleted=0;
CREATE INDEX places_live ON places(deleted, name);

CREATE TABLE departures(
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  origin_place_id TEXT NOT NULL REFERENCES places(id),
  destination_place_id TEXT NOT NULL REFERENCES places(id),
  weekdays INTEGER NOT NULL CHECK(weekdays BETWEEN 1 AND 127),
  arrive_time TEXT NOT NULL,
  end_time TEXT,
  mode TEXT NOT NULL DEFAULT 'bicycle' CHECK(mode IN ('bicycle','car')),
  buffer_min INTEGER NOT NULL DEFAULT 5 CHECK(buffer_min BETWEEN 0 AND 240),
  remind INTEGER NOT NULL DEFAULT 1 CHECK(remind IN (0,1)),
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX departures_live ON departures(active, deleted);
CREATE INDEX departures_origin ON departures(origin_place_id);
CREATE INDEX departures_destination ON departures(destination_place_id);

CREATE TABLE travel_estimates(
  id TEXT PRIMARY KEY,
  origin_place_id TEXT NOT NULL REFERENCES places(id),
  destination_place_id TEXT NOT NULL REFERENCES places(id),
  mode TEXT NOT NULL CHECK(mode IN ('bicycle','car')),
  duration_min INTEGER NOT NULL CHECK(duration_min BETWEEN 1 AND 1440),
  static_duration_min INTEGER CHECK(static_duration_min BETWEEN 1 AND 1440),
  distance_m INTEGER CHECK(distance_m >= 0),
  source TEXT NOT NULL CHECK(source IN ('manual','google_routes')),
  traffic TEXT NOT NULL CHECK(traffic IN ('static','live','predicted','manual','unknown')),
  computed_at TEXT NOT NULL,
  valid_until TEXT,
  UNIQUE(origin_place_id, destination_place_id, mode)
);
CREATE INDEX travel_estimates_pair ON travel_estimates(origin_place_id, destination_place_id);
```

Notes:

- Weekday bitmask uses the existing `schedule_items` convention (Monday-first bits `1..64`).
- `arrive_time`/`end_time` are local `HH:MM` strings interpreted in `settings.timezone` (explicit IANA timezone) at occurrence expansion; stored values are wall-clock, derived instants are UTC.
- `UNIQUE(origin_place_id, destination_place_id, mode)` is the cache key; `SetTravelEstimate` upserts by that key while preserving/creating a ULID `id` and writing an audit event in the same transaction.
- No API key column exists anywhere; `google_routes_enabled` and `travel_live_refresh` are booleans in the existing `settings.preferences` JSON, default `false` via `#[serde(default)]`.

## Rust Types (`model.rs`)

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TravelMode { #[default] Bicycle, Car }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EstimateSource { Manual, GoogleRoutes }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrafficBasis { Static, Live, Predicted, Manual, Unknown }

pub struct Place { id, name, address, is_home, notes, created_at, updated_at, deleted_at: Option<DateTime<Utc>> }

pub struct Departure {
  id, title, origin_place_id, destination_place_id, weekdays: u32,
  arrive_time: String, end_time: Option<String>, mode: TravelMode,
  buffer_min: u32, remind: bool, active: bool, notes,
  created_at, updated_at, deleted_at: Option<DateTime<Utc>>,
}

pub struct TravelEstimate {
  id, origin_place_id, destination_place_id, mode: TravelMode,
  duration_min: u32, static_duration_min: Option<u32>, distance_m: Option<u32>,
  source: EstimateSource, traffic: TrafficBasis,
  computed_at: DateTime<Utc>, valid_until: Option<DateTime<Utc>>,
}

pub struct DepartureOccurrence {
  departure_id: String, title: String, date: NaiveDate,
  arrive_utc: DateTime<Utc>, leave_utc: Option<DateTime<Utc>>,
  end_utc: Option<DateTime<Utc>>,
  origin_place_id: String, destination_place_id: String,
  mode: TravelMode, travel_min: Option<u32>, buffer_min: u32,
}
```

Settings additions (serde default false): `google_routes_enabled: bool`, `travel_live_refresh: bool`.

Snapshot additions: `places: Vec<Place>` (live), `departures: Vec<Departure>` (live), `travel_estimates: Vec<TravelEstimate>` (estimates whose places are live), `today_departures: Vec<DepartureOccurrence>`, `upcoming_departures: Vec<DepartureOccurrence>` (next 7 days including today). ExportBundle additions (`#[serde(default)]` for backwards-compatible import): `places`, `departures`, `travel_estimates`.

## Commands and Responses

| Command                                                                                                                                                  | Validation / behavior                                                                                                                                                                                                                                                   | Response                                        |
| -------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| `ListPlaces`                                                                                                                                             | Read-only; live places ordered Home first, then name.                                                                                                                                                                                                                   | `Response::Places(Vec<Place>)`                  |
| `SavePlace { id: Option<String>, name, address, is_home, notes }`                                                                                        | Create (no id) or update; trimmed non-empty name/address with caps; if `is_home`, clear other live homes in the same transaction (audit `unset_home` for the old home and `save_place` for this one).                                                                   | `Response::Place(Place)`                        |
| `DeletePlace { id, dry_run }`                                                                                                                            | Reject if Home or referenced as origin/destination by a live departure, listing blockers; dry run performs all checks and writes nothing; otherwise soft-delete + audit.                                                                                                | `Response::Place(Place)` (unchanged on dry run) |
| `ListDepartures`                                                                                                                                         | Read-only; live departures.                                                                                                                                                                                                                                             | `Response::Departures(Vec<Departure>)`          |
| `CreateDeparture { title, origin_place_id, destination_place_id, weekdays, arrive_time, end_time, mode: Option<TravelMode>, buffer_min, remind, notes }` | Validate live places, `origin != destination`, weekdays 1–127, `HH:MM`, optional end > arrive, buffer 0–240; `mode` defaults to `TravelMode::Bicycle` when omitted.                                                                                                     | `Response::Departure(Departure)`                |
| `UpdateDeparture { id, title, origin_place_id, destination_place_id, weekdays, arrive_time, end_time, mode, buffer_min, remind, active, notes }`         | Same validation against live places; soft-deleted departure rejected.                                                                                                                                                                                                   | `Response::Departure(Departure)`                |
| `SetDepartureMode { id, mode }`                                                                                                                          | Quick Bike/Car switch from list card; updates mode + updated_at + audit.                                                                                                                                                                                                | `Response::Departure(Departure)`                |
| `DeleteDeparture { id, dry_run }`                                                                                                                        | Dry run checks and writes nothing; otherwise soft-delete + audit.                                                                                                                                                                                                       | `Response::Departure(Departure)`                |
| `SetTravelEstimate { origin_place_id, destination_place_id, mode, duration_min, static_duration_min, distance_m, source, traffic, valid_until }`         | Validate live distinct places, duration 1–1440, static 1–1440 if present, non-negative distance; upsert by `(origin, destination, mode)`; audit `travel_estimate` with before/after (no secrets). Called by manual save and by Tauri after a successful Google refresh. | `Response::TravelEstimate(TravelEstimate)`      |

Tauri-only commands (not `Command` enum variants, because they use network/OS):

| Tauri command                                                                                                        | Behavior                                                                                                                                                                                                                                    |
| -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `google_routes_status() -> { enabled: bool, key_present: bool }`                                                     | Reads `google_routes_enabled` from core + credential-store presence. Never returns the key.                                                                                                                                                 |
| `set_google_routes_key(key: String) -> status`                                                                       | Trim, validate non-empty/bounded length, store in OS credential store; return status only.                                                                                                                                                  |
| `clear_google_routes_key() -> status`                                                                                | Remove from credential store; return status.                                                                                                                                                                                                |
| `refresh_travel_estimate { origin_place_id, destination_place_id, mode, departure_id?: Option<String> } -> Response` | Requires opt-in + key. Reads addresses/next occurrence with core lock, releases lock, calls `computeRoutes`, re-locks, verifies addresses unchanged, executes `SetTravelEstimate` (`source = google_routes`). Errors leave cache untouched. |
| `open_maps_directions { origin_place_id, destination_place_id, mode }`                                               | Core reads addresses; shell builds Google Maps directions URL (`travelmode=bicycling` for Bicycle, `driving` for Car) and opens externally.                                                                                                 |

## Invariants

- At most one live place has `is_home = 1`.
- Leave time is never stored: `leave_utc = arrive_utc − (duration_min + buffer_min)` only when an estimate exists for the departure's current mode; otherwise `None`.
- Mode switching never mutates or copies estimates between modes; a missing car estimate yields `leave_utc = None` until entered/refreshed.
- Departures never appear in `tasks`, `recurrence_previews`, `capacity`, `planned_day` or `Inbox`/`Completed`.
- Every write command and its append-only `events` row commit atomically; deleting places/departures is soft delete (`deleted = 1`, `updated_at` set, audit payload includes before/after).
- Google refresh results are only cached after success; failed requests write no estimate/audit row (except P3 refresh-attempt bookkeeping events on wakeup).
- The API key is never serialized into core types, snapshots, export bundles, settings, audit payloads, error messages or logs.
