# Quickstart and Validation: Places and Departures

## Prerequisites

- Dayboard dev environment per repository README (`npm ci`, Rust toolchain, Tauri prerequisites).
- Optional live API check: your own Google Maps API key (a Maps Demo Key works; 100 `computeRoutes` requests/day). Do not commit it or paste it into files/logs.

## Manual validation (after implementation)

### 1. Offline local-first flow (P1)

1. Start the desktop app (`npm run desktop`) with no Google key configured.
2. Open **Places**. Verify the "Set your Home address" empty state; save Home (name, address).
3. Add place **Gym** with its address.
4. Add a departure: origin should default to **Home**; destination **Gym**; pick e.g. Monday; "Be there by" 18:00; mode control should show **Bike** selected by default; buffer 5; remind on.
5. Enter a manual Bike travel time of 20 minutes for Home → Gym. Verify the departure card shows **Leave 17:35** and Today shows it under **Leaving today**.
6. Confirm **Gym does not appear in Inbox/Completed/task counts/capacity** and has no task checkbox.
7. Switch the departure to **Car** on its card. If no car estimate exists, verify the UI asks for a car travel time and shows no leave time; add a manual 12 minute car estimate and verify **Leave 17:43**.
8. Confirm the Google Maps button opens:
   - bike: `https://www.google.com/maps/dir/?api=1&origin=…&destination=…&travelmode=bicycling`
   - car: same with `travelmode=driving`
9. Switch back to Bike and verify the bike leave time returns. Create another departure and verify it starts on **Bike** again.
10. Edit Home's address and verify cached estimates are flagged stale, not silently treated as fresh.

### 2. Reminders (P2)

1. Create a departure arriving in ~2 minutes with a 1 minute manual estimate and 0 buffer, reminders on.
2. Quit and reopen before leave time; verify the OS notification fires at `arrive − travel − buffer`, not at arrival, and only once.
3. Verify a departure with no estimate or reminders off produces no notification.

### 3. Google Routes opt-in (P2)

1. In **Preferences → Travel**, confirm Google Routes is off by default and no key is stored.
2. With it off (or no key), attempt a refresh from Places: verify no request is sent and a clear message explains how to enable it.
3. Enter your Google Maps API key in the password field and save; verify the input clears, status shows key present, and the key does not appear in `dayboard.sqlite3`, JSON/Markdown exports, audit events, or logs.
4. With a network monitor open, refresh Home → Gym for **Bike**: expect exactly one `POST https://routes.googleapis.com/directions/v2:computeRoutes` with `travelMode: "BICYCLE"`, no `routingPreference`, no `departureTime`, and header `X-Goog-FieldMask: routes.duration,routes.staticDuration,routes.distanceMeters`. Verify cached minutes and source/timestamp update and leave time recalculates.
5. Refresh for **Car**: expect `travelMode: "DRIVE"` and `routingPreference: "TRAFFIC_AWARE"`; with an upcoming car departure, a future `departureTime` (predicted traffic), otherwise no `departureTime` (live now). Verify the cache updates.
6. Disable the opt-in or remove the key; verify refresh is blocked and no request is sent.
7. Error checks (offline, invalid key, exhausted demo quota, fake address with no route): verify a readable error shows without key leakage and the previous cached estimate/leave reminder remains intact.
8. **Demo key check without the UI** (optional; do not save the key in the repo):
   - Run the built app or a temporary shell call using the key from your own environment; one bicycle `computeRoutes` request for your Home → Gym addresses should return a route with `duration`/`staticDuration`. This confirms the demo key is enabled for Routes (not Matrix).
9. Confirm opening Google Maps directions makes no Dayboard API request.

### 4. Optional pre-trip live refresh (P3)

1. Enable "Refresh car traffic shortly before I leave" in Preferences → Travel (requires opt-in + key).
2. Create a Car departure about 16–20 minutes ahead (leave time ~1–5 minutes ahead with buffer/travel) or temporarily test with a controllable clock/mock adapter.
3. Verify one refresh wakeup runs before leave time, updates the cached car estimate (audited), and the final leave notification fires at the recalculated time.
4. Verify a bicycle departure and a car departure without a car estimate do not arm refresh wakeups.
5. Simulate no network/key removal at refresh time: verify one attempt is recorded, no repeated retry, and the cached estimate's reminder fires once.

### 5. Data and migration checks

1. Run `cargo test --workspace` including migration from a v6 database fixture and fresh v7 creation.
2. Export JSON; verify it includes `places`, `departures`, `travel_estimates`, contains no API key, and imports into a fresh database preserving them. Import an older export without those fields and verify it still succeeds.
3. Backup/restore still works; no new secret files are created in the repo or exports directory.

## Automated checks

```text
npm ci
npm run schemas        # after Rust model changes; commit regenerated docs/schemas
npm run check
npm run lint
npm test
npm run build
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Live Google API validation requires the user's own key and is recorded manually; CI must not use real keys or depend on Google availability.

### Actionable reminders

1. With no chat provider, type “Remind me to leave for the dentist tomorrow at 4 PM”. Verify the date and timezone, then approve and check Reminders.
2. Add two times for a task. Hide Dayboard to the tray. Snooze the first popup and dismiss the second. Verify the task remains active.
3. Restart with an alert pending. Verify it returns, then dismiss it and confirm it stays dismissed.
