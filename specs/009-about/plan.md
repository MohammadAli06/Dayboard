# Implementation plan
Svelte About panel reads the Tauri build configuration. Tauri checks a fixed GitHub endpoint on demand with timeout and opens only the official release page via the platform handler. Rust core compares semantic versions.
## Constitution check
No background networking, credentials, telemetry, database writes or schema migration. Test DOM states, comparison and Windows packaging.
