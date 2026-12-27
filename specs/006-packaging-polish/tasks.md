# Tasks

- [x] T001 Add `autostart` and `onboarded` settings defaults.
- [x] T002 Implement idempotent Windows/macOS/Linux autostart writers and apply them on save/startup.
- [x] T003 Add the autostart checkbox and first-run welcome card.
- [x] T004 Add installer metadata and the release/signing/updater guide.
- [x] T005 Add and run the core benchmark; record measurements.
- [x] T006 Extend tests and run all checks plus a native onboarding/autostart smoke flow.

## Manual acceptance still pending

- [ ] A001 Validate the autostart entry in a packaged build on Windows, macOS and Linux.
- [ ] A002 Build and install on a clean VM; sign Windows and notarize macOS.
- [ ] A003 Enable the Tauri updater once an update endpoint and signing key are provided.

## Windows startup fix

- [x] T007 Defer window creation until command state is registered and test both window configurations.
- [x] T008 Check Preferences and AI Chat in the release executable on first launch and restart.
