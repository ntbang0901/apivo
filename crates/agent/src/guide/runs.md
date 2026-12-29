# Sends and runs

- `send_request` sends one saved request. `preview: true` builds it and sends nothing. `patch` and `variables` change only this send.
- `run_tests` runs a folder or collection in order, then reports totals and failures.
- A call that takes long answers `{"status": "running" | "waiting_for_user", "id"}`. Call `read_result` with that `id` to wait for it. It runs once, however long the user takes.
- `read_result` parts: `summary`, `request`, `headers`, `body`, `shape`, `tests`, `console`, `failures`.
- Never send again just because an answer was lost: the server may have received it.
