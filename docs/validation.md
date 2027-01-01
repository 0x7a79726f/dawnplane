# Technical validation (2026-12-31)

Required before committing to implementation details. Findings below are from
official docs and crate source, not assumed.

## OpenCode (agent runtime, V2 HTTP API)

Validated 2026-12-31 against the OpenCode V2 API reference and OpenAPI 3.1
document.

- **Transport**: OpenCode exposes an HTTP API. Each organization-owned agent
  runtime's config specifies the OpenCode server `base_url`; agents reference
  that runtime and keep their own OpenCode `agent` name in config.
  `UPSTREAM_BASE_URLS` is for Dawnplane's own public-facing base URLs, not an
  allow-list for runtime endpoints.
- **Sessions**: `POST /api/session` accepts `location.directory` from the run's
  per-invocation location (project/task workspace) and returns `data.id`.
    OpenCode owns session persistence; Dawnplane stores the returned ID in
    `dawnplane_agent_sessions.runtime_session_id` and reuses the session only for
    the same task, agent, and resolved location within one organization.
- **Prompt lifecycle**: `POST /api/session/{id}/prompt` with `{"text": ...}`
  returns once the message is queued, not when the turn completes.
  `POST /api/experimental/session/{id}/wait` waits for idle but is explicitly
  experimental. Dawnplane matches the persisted prompt to its completion and
  assistant output in `GET /api/session/{id}/message`.
- **Recovery**: Session creation and prompt submission accept client IDs and
  return the original record when retried with the same ID. Dawnplane uses its
  session and run UUIDs for these IDs. After a lease expires, recovery uses the
  same IDs; an unconfirmed outcome leaves the run active for another attempt.
- **Events**: `GET /api/event` is live-only and volatile; slow consumers fail
  and events during disconnects are missed. Durable run state and events must
  stay in PostgreSQL; recovery must reconcile by querying session state and
  messages, not by replaying events.
- **Interrupt**: `POST /api/session/{id}/interrupt` returns
  `{"interrupted": bool}`.
- **Permissions/forms**: pending permission and form routes can block a
  session. Approval handling is not implemented yet; do not auto-approve.

Sources:

- https://opencode.ai/docs/build/api/
- https://opencode.ai/docs/openapi.json

## Apalis (PostgreSQL persistence, concurrency, retry, crash recovery)

Implemented with `apalis` 1.5.0 and `apalis-postgres` 1.3.0 on SQLx 0.9.
`PostgresStorage::setup` runs at startup, invocation enqueues inside the run
transaction, and the worker executes jobs from the `dawnplane.agent_runs`
queue. Run history lives only in `dawnplane_agent_runs`; there is no separate
application event log.

Versions checked: `apalis` 1.5.0, `apalis-postgres` 1.3.0.

- **Storage**: `apalis-postgres` is built on SQLx and owns its own `apalis`
  schema, including `apalis.jobs` and `apalis.workers`. `PostgresStorage::setup`
  applies its migrations.
- **Claiming / concurrency**: jobs are claimed with
  `FOR UPDATE SKIP LOCKED` inside `apalis.get_jobs`; `WorkerBuilder::concurrency`
  limits in-flight jobs per worker.
- **Retry**: retries are a Tower middleware layer on the worker
  (`RetryPolicy`, `BackoffRetryPolicy`). Failed jobs are also eligible for
  re-claim while `attempts < max_attempts`; retry delay is persisted via
  `run_at`.
- **Crash recovery**: workers heartbeat; `reenqueue_orphaned` moves `Running`
  or `Queued` jobs on a dead worker (heartbeat timeout
  `heartbeat_interval * missed_heartbeats`, default 30s * 10 = 300s) back to
  `Pending`, increments `attempts`, and records the reason. This is
  at-least-once, not exactly-once: a crash after side effects but before result
  acknowledgement can repeat the handler.
- **Implication**: job handlers must be idempotent. Session-level concurrency
  is still enforced in our own schema by the partial unique index on active
  `dawnplane_agent_runs`; Apalis is the scheduler, not the session lock.

Sources:

- https://docs.rs/apalis/1.5.0/apalis/
- https://docs.rs/apalis-postgres/1.3.0/apalis_postgres/
- `apalis-postgres` migrations (`get_jobs`, `reenqueue_orphaned`) and
  `src/queries/*`.
