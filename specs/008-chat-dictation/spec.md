# Feature Specification: Windows chat dictation
## User Scenarios & Testing
### User Story 1 - Consent (Priority: P1)
A Windows user opens Preferences > Providers, learns about Windows online speech processing and enables voice typing. Reopening preserves the choice. Disabling it prevents further launches from Dayboard.
### User Story 2 - Dictate a draft (Priority: P1)
With a provider enabled, press the microphone to dictate into Message using Windows input settings. Review and edit before sending.
### Edge Cases
Disabled consent leads to settings. Permission denial, unavailable speech and focus loss preserve typed text. Other systems retain keyboard chat.
## Requirements
### Functional Requirements
- FR1 Default to off for new and upgraded profiles and persist consent with preferences.
- FR2 Launch only from the focused main window on request with consent. Let Windows manage microphone, input language, permission and stop controls.
- FR3 Keep drafts editable, give recovery guidance and never send automatically or store audio.
### Key Entities
One per-profile preference and the existing unsent message.
## Success Criteria
### Measurable Outcomes
SC1 Both new and upgraded profiles require opt-in. SC2 One click after opt-in opens voice typing with Message focused. SC3 Zero provider requests on microphone activation or denial.
## Assumptions
Microphone means speech to text. Windows manages speech independently of Dayboard.
