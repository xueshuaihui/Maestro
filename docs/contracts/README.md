# Machine-readable Contracts

| File | Purpose | Authoritative for |
|---|---|---|
| `ipc.schema.json` | JSON-RPC envelopes, request/result payloads, shared objects and event payloads | field types and validation |
| `commands.yaml` | command method names, mutation/idempotency policy and schema references | UI-to-Daemon method catalog |
| `events.yaml` | event names, aggregate type and payload schema reference | Daemon-to-UI event catalog |
| `schema.sql` | current SQLite snapshot | database structure |
| `traceability.csv` | every PRD/NFR requirement to design, Task and Test | requirement closure |

Every mutating command with `idempotency_required=true` must reference a request schema whose `required` includes `idempotency_key`. Every command schema reference must resolve to `ipc.schema.json#/$defs/*`. Every event payload schema must resolve likewise. Command and event contract changes require compatibility tests and version review.
