# Implementation Plan: Windows chat dictation
## Summary
Use the built-in Windows voice typing panel with the existing chat textarea.
## Technical Context
Svelte focuses Message. A Tauri command verifies the saved preference through core and checks foreground ownership before sending the fixed Win+H chord using windows-sys. No arbitrary keys or text cross this boundary.
## Constitution Check
Pass. Audited Settings handles persistence. No audio capture, polling, provider call or new Dayboard network client.
## Project Structure
Core model, tests and generated schemas cover consent. src-tauri owns Windows integration. App, Chat and lib/api provide controls. Validate with workspace checks and a Windows release smoke test.
