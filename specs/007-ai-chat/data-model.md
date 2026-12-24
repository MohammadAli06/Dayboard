# Data model and contracts
Settings.providers defaults to an empty list for legacy records. ChatRequest and ChatReply use the schemas in docs/schemas. Only the session holds the conversation. ApplyDraft creates project rows, tasks, search projections and audit entries together using the normal IDs, timezone and timestamps. The UI can discard a draft without a write.
