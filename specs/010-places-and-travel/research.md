# Research and Decisions: Places and Departures

## 1. Google Routes API (`computeRoutes`)

- Endpoint: `POST https://routes.googleapis.com/directions/v2:computeRoutes`.
- A response field mask is mandatory: `X-Goog-FieldMask: routes.duration,routes.staticDuration,routes.distanceMeters`. Avoid `*` and top-level `routes` to keep responses small and billing predictable.
- Waypoints accept `{ "address": "..." }` directly, so no separate Geocoding/Places call is needed for v1. Place IDs/latLng are not required.
- `duration`/`staticDuration` are protobuf duration strings (e.g. `"123.4s"`); parse seconds and round up to whole minutes so leave reminders are conservative.
- `routes: []` means no route found; treat as a typed error, not success.
- **Bicycle**: send `travelMode: "BICYCLE"` only. `routingPreference` is valid only for `DRIVE`/`TWO_WHEELER` and makes the request fail for other modes. Do not send `departureTime`; bicycle routing is traffic-independent (`duration == staticDuration`).
- **Car**: send `travelMode: "DRIVE"` and `routingPreference: "TRAFFIC_AWARE"`. Without `departureTime`, duration uses live traffic now. With a future RFC 3339 `departureTime`, it uses predicted traffic for that time. `TRAFFIC_AWARE_OPTIMAL` is higher latency/less predictable and unnecessary here.
- Note: `TWO_WHEELER` is motorized two-wheeler routing (Enterprise SKU) and is not the same as bicycle.
- Billing/SKU: `TRAFFIC_AWARE` triggers Compute Routes Pro; plain `BICYCLE` requests have no Pro feature. Essentials and Pro both have monthly no-cost caps on billed accounts. The user's **Maps Demo Key** supports `computeRoutes` with a documented limit of **100 requests/day per API**, no billing account, intended for prototyping (not production). The app uses the same `X-Goog-Api-Key` header and does not distinguish key types.
- Because recurrence is weekly, cache-first avoids repeated requests. Each manual refresh costs one request; optional P3 live refresh costs at most one request per car occurrence.
- Sources: Google Routes `computeRoutes` reference, Routes usage-and-billing, SKU details, and Maps Demo Key setup docs (accessed 2026-12-29).

## 2. Leave time and recurrence

- A departure's meaningful instant for the user is "be there by" (`arrive_time`, local in the configured IANA timezone). The actionable instant is `leave_utc = arrive_utc − travel_min − buffer_min`.
- Weekly recurrence uses the same weekday bitmask as `schedule_items` (`weekdays` 1–127) and local `HH:MM` time; resolved to UTC per occurrence with `chrono-tz`. Leave times may fall on the previous local day, so Today's list checks both arrival and leave local dates.
- Leave time is derived rather than stored, so mode switch, buffer edit, or estimate refresh immediately updates every future occurrence and the next timer.
- No estimate → no leave time and no reminder; UI provides manual entry as the offline path.

## 3. Reminders without polling

- The existing `next_wakeup` collects the earliest candidate and the Tauri loop sleeps on `tokio::select!` between that wakeup, a `Notify` on mutations, and local midnight. Adding departure leave-time wakeups requires no polling or new timer.
- Delivery bookkeeping uses the existing append-only `reminder_delivered` events keyed per occurrence (`departure_id:date`) so each occurrence fires once; adding `WakeupKind::Departure` and entity mapping preserves existing task/schedule/exam behavior.
- P3 pre-trip live refresh uses a separate earlier `TravelRefresh` wakeup (15 minutes before leave time, car only, opt-in). The loop handles it without showing a notification, makes one request, persists the updated estimate, marks the attempt (even on failure/missing key), and lets the loop arm the final departure reminder. This avoids polling and bounds network use to one call per occurrence.

## 4. Key storage and network boundary

- Core (`dayboard-core`) stays network-free per constitution. The Tauri shell already depends on `reqwest` for About update checks, so the HTTP adapter goes in `src-tauri/src/routes.rs`.
- API key must not enter SQLite: settings are included in snapshots/exports and the DB is not encrypted; the key is stored in the OS credential store via a new shell-only credential-store crate (for example `keyring`). UI sends the key once through a Tauri command and afterwards only sees `key_present: bool`.
- Add `google_routes_enabled` (default false) and `travel_live_refresh` (default false) as audited Settings booleans. Network calls require opt-in + stored key and are triggered only by explicit refresh or the opt-in pre-trip wakeup.
- Never hold the core mutex across network calls (existing code follows the same rule for notifications/tray). Re-check place addresses after the request so an in-flight refresh cannot cache a duration for an edited address.
- Credential-store availability differs across Linux CI/desktop environments; isolate in `key_store.rs`, surface clear errors, and never silently fall back to storing the key in SQLite/exports.

## 5. Google Maps directions links (zero-key)

- `https://www.google.com/maps/dir/?api=1&origin=<encoded address>&destination=<encoded address>&travelmode=bicycling|driving`.
- No API key, no network call from Dayboard; opening uses the existing `open_external` platform handler. Default departure mode is Bicycle → `bicycling`; Car → `driving`.

## 6. Alternatives rejected

- **Distance Matrix / Route Matrix**: unnecessary for one origin → one destination and billed per element; `computeRoutes` gives richer per-route duration/staticDuration and matches the user's request.
- **Geocoding + Places autocomplete in v1**: adds another API/SKU and network surface; typed address strings work directly with Routes. Can be added later.
- **Modeling departures as tasks**: tasks are completable, roll over, count toward capacity and live in Inbox/Completed; trips are recurring commitments with derived leave times. Reusing tasks would distort task semantics, capacity and UI. Departures are a separate entity/view.
- **Storing leave time in the DB**: would go stale on mode/buffer/estimate changes; deriving it keeps one source of truth.
- **Auto-fetch on app start / every open**: violates opt-in, no-idle-network and monthly/demo quota discipline.

## 7. Open implementation details (resolved in plan)

- Mode set is exactly `bicycle` (default) and `car`; no walking/transit/motorcycle in v1.
- One estimate per `(origin, destination, mode)`; no per-departure override in v1.
- Existing colors/components are reused; no chart/map embed; no countdown ticker.
