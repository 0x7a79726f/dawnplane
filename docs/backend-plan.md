# Backend feature tracker

Last checked: January 1, 2027, against the current working tree. **MVP estimate: roughly 60% by feature coverage.** The next milestone is a complete agent run through the public API, without seeding projects or tasks in SQL.

**Status:** Done = available at its intended entry point; Partial = some functionality is usable; Schema only = stored in PostgreSQL with no public API; Missing = no working feature; Unverified = requires a live integration check.

## MVP features

| Feature | Status | Available today | Completion criteria |
| --- | --- | --- | --- |
| Service startup and health | Done | Axum startup, PostgreSQL migrations, `/healthz`, and `/readyz` checks for PostgreSQL and Memcached. | Live startup and failure checks are tracked below. |
| Authentication | Done | Signup, login, rotating refresh tokens, logout, and current-user lookup. | — |
| Authorization and rate limiting | Done | Organization roles and permission checks; Memcached-backed session and role caching and API rate limiting. | Verify new endpoints reject cross-organization access as they are added. |
| Organizations | Partial | Create, get, archive, and list members of a known organization. | A signed-in user can list their organizations. |
| Membership administration | Partial | Admins can create an organization user with a permitted role; members can be listed. | Admins can change or remove memberships subject to role rules, and cached permissions are invalidated. |
| Projects | Schema only | Organization-scoped persistence and workspace location. | A member can create, list, and fetch projects through the API. |
| Tasks | Partial | Task persistence and workspace resolution are used by the invocation path. No public task API. | A member can create, list, and fetch tasks and update task status or workspace location through the API. |
| Agent runtimes | Partial | Create, list, and fetch organization runtimes; OpenCode runtime supported. | Authorized users can update runtime configuration, with documented behavior for existing sessions. |
| Agents | Partial | Create, list, and fetch agents with separate agent-level configuration. | Authorized users can update agent configuration, with documented behavior for existing sessions. |
| Agent invocation and output | Done | Invoke on an existing task; Apalis queues work transactionally; the worker reuses scoped sessions and persists output; the API fetches runs by ID. | Verify the full client workflow once project and task APIs exist. |
| Run recovery | Done | Worker reconciliation, one active run per session, retry handling, and manual requeue. | Verify recovery after restarting a worker against live OpenCode. |
| Run history | Partial | Run records persist and are retrievable by ID. | A member can list paginated run history for a task. |
| Run cancellation | Partial | OpenCode adapter can interrupt a session. | Authorized clients can cancel queued or running work; completion and recovery races leave consistent run state. |
| Runs blocked on OpenCode input | Missing | Pending permissions or forms can block sessions; no Dawnplane handling. | Clients can tell when a run needs input. Decide whether the MVP also needs an authorized response API. |
| Live integration verification | Unverified | PostgreSQL-backed suite, in-process OpenCode stub, and test cache. | Smoke-test startup, a full run, restart/recovery, and dependency outages with live PostgreSQL, Memcached, and OpenCode. |
| Self-host and API documentation | Partial | Developer setup and technical validation notes exist. | Document self-host setup and the supported API workflow. |

## Priority order

1. **First run through the API:** organization discovery → project/task APIs → end-to-end test covering signup through completed output with no SQL seeding.
2. **Operate repeat runs:** task run history, cancellation, blocked-run visibility, and agent/runtime updates.
3. **Release:** membership administration, live integration checks, and self-host/API documentation.

**MVP exit criterion:** An organization member can discover their organization, create a task, invoke a configured agent, and retrieve its output and run history through the API. An administrator can manage access and recover stalled runs.

## Follow-up features

| Feature | Status | Available today |
| --- | --- | --- |
| Conversations, messages, and mentions | Schema only | Tables and relationships; no public API. |
| Message search | Schema only | PostgreSQL full-text index and schema coverage; no public API. |
| Task dependency editing | Schema only | Dependency relationships and cycle prevention; no public API. |
| Live run streaming | Missing | Clients can fetch the run by ID; no Dawnplane event stream. |
| Additional runtimes | Missing | The adapter interface exists; OpenCode is the implemented runtime. |

## Verification

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the full PostgreSQL-backed `cargo test` suite passed (52 tests). The tests did not validate live Memcached or OpenCode.
