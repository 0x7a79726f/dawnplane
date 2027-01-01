CREATE TABLE dawnplane_users (
    id UUID PRIMARY KEY,
    actor_id UUID NOT NULL UNIQUE,
    email TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE dawnplane_user_credentials (
    user_id UUID PRIMARY KEY REFERENCES dawnplane_users(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE dawnplane_refresh_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES dawnplane_users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX dawnplane_refresh_tokens_user_id_idx
    ON dawnplane_refresh_tokens (user_id)
    WHERE revoked_at IS NULL;

CREATE TABLE dawnplane_organizations (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    is_archived BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE dawnplane_organization_users (
    organization_id UUID NOT NULL REFERENCES dawnplane_organizations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES dawnplane_users(id) ON DELETE CASCADE,
    -- OrganizationRole: member=0, admin=1, owner=2
    role INTEGER NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (organization_id, user_id)
);

CREATE INDEX dawnplane_organization_users_user_id_idx
    ON dawnplane_organization_users (user_id);

CREATE TABLE dawnplane_agent_runtimes (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES dawnplane_organizations(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    config JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (organization_id, id),
    UNIQUE (organization_id, name)
);

CREATE TABLE dawnplane_agents (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES dawnplane_organizations(id) ON DELETE RESTRICT,
    actor_id UUID NOT NULL UNIQUE,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    agent_runtime_id UUID NOT NULL,
    config JSONB NOT NULL DEFAULT '{}'::jsonb,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    is_archived BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (organization_id, id),
    FOREIGN KEY (organization_id, agent_runtime_id)
        REFERENCES dawnplane_agent_runtimes(organization_id, id) ON DELETE RESTRICT
);

CREATE INDEX dawnplane_agents_organization_id_agent_runtime_id_idx
    ON dawnplane_agents (organization_id, agent_runtime_id);

CREATE TABLE dawnplane_actors (
    id UUID PRIMARY KEY,
    -- ActorKind: human=0, agent=1, system=2
    kind INTEGER NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE dawnplane_users
    ADD CONSTRAINT dawnplane_users_actor_id_fkey
        FOREIGN KEY (actor_id) REFERENCES dawnplane_actors(id) ON DELETE RESTRICT;

ALTER TABLE dawnplane_agents
    ADD CONSTRAINT dawnplane_agents_actor_id_fkey
        FOREIGN KEY (actor_id) REFERENCES dawnplane_actors(id) ON DELETE RESTRICT;

CREATE TABLE dawnplane_conversations (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES dawnplane_organizations(id) ON DELETE RESTRICT,
    title TEXT NOT NULL DEFAULT '',
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_archived BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (organization_id, id)
);

CREATE TABLE dawnplane_messages (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL,
    conversation_id UUID NOT NULL,
    sender_id UUID NOT NULL REFERENCES dawnplane_actors(id) ON DELETE RESTRICT,
    content TEXT NOT NULL,
    parent_message_id UUID,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    content_tsv tsvector GENERATED ALWAYS AS (to_tsvector('english', content)) STORED,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (conversation_id, id),
    UNIQUE (organization_id, id),
    FOREIGN KEY (organization_id, conversation_id) REFERENCES dawnplane_conversations(organization_id, id) ON DELETE CASCADE,
    FOREIGN KEY (conversation_id, parent_message_id) REFERENCES dawnplane_messages(conversation_id, id) ON DELETE SET NULL (parent_message_id)
);

CREATE INDEX dawnplane_messages_conversation_id_timeline_idx
    ON dawnplane_messages (conversation_id, created_at, id);
CREATE INDEX dawnplane_messages_content_tsv_idx ON dawnplane_messages USING GIN (content_tsv);
CREATE INDEX dawnplane_messages_parent_message_id_idx ON dawnplane_messages (parent_message_id)
    WHERE parent_message_id IS NOT NULL;

CREATE TABLE dawnplane_message_mentions (
    organization_id UUID NOT NULL,
    message_id UUID NOT NULL,
    agent_id UUID NOT NULL,
    PRIMARY KEY (message_id, agent_id),
    FOREIGN KEY (organization_id, message_id) REFERENCES dawnplane_messages(organization_id, id) ON DELETE CASCADE,
    FOREIGN KEY (organization_id, agent_id) REFERENCES dawnplane_agents(organization_id, id) ON DELETE CASCADE
);

CREATE INDEX dawnplane_message_mentions_agent_id_idx
    ON dawnplane_message_mentions (agent_id, message_id);

CREATE TABLE dawnplane_projects (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES dawnplane_organizations(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    location TEXT NOT NULL,
    is_archived BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (organization_id, id)
);

CREATE TABLE dawnplane_tasks (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL,
    project_id UUID NOT NULL,
    conversation_id UUID NOT NULL,
    parent_task_id UUID,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    -- TaskStatus: pending=0, in_progress=1, blocked=2, completed=3, failed=4, cancelled=5
    status INTEGER NOT NULL,
    created_by_actor_id UUID NOT NULL REFERENCES dawnplane_actors(id) ON DELETE RESTRICT,
    assignee_agent_id UUID,
    location TEXT,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    is_archived BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    UNIQUE (organization_id, id),
    FOREIGN KEY (organization_id, project_id) REFERENCES dawnplane_projects(organization_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (organization_id, conversation_id) REFERENCES dawnplane_conversations(organization_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (organization_id, parent_task_id) REFERENCES dawnplane_tasks(organization_id, id) ON DELETE SET NULL (parent_task_id),
    FOREIGN KEY (organization_id, assignee_agent_id) REFERENCES dawnplane_agents(organization_id, id) ON DELETE SET NULL (assignee_agent_id)
);

CREATE INDEX dawnplane_tasks_project_id_idx ON dawnplane_tasks (project_id);
CREATE INDEX dawnplane_tasks_conversation_id_idx ON dawnplane_tasks (conversation_id);
CREATE INDEX dawnplane_tasks_parent_task_id_idx ON dawnplane_tasks (parent_task_id)
    WHERE parent_task_id IS NOT NULL;
CREATE INDEX dawnplane_tasks_assignee_agent_id_idx ON dawnplane_tasks (assignee_agent_id)
    WHERE assignee_agent_id IS NOT NULL;

CREATE TABLE dawnplane_task_dependencies (
    organization_id UUID NOT NULL,
    task_id UUID NOT NULL,
    depends_on_task_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (task_id, depends_on_task_id),
    FOREIGN KEY (organization_id, task_id) REFERENCES dawnplane_tasks(organization_id, id) ON DELETE CASCADE,
    FOREIGN KEY (organization_id, depends_on_task_id) REFERENCES dawnplane_tasks(organization_id, id) ON DELETE CASCADE
);

CREATE INDEX dawnplane_task_dependencies_depends_on_task_id_idx
    ON dawnplane_task_dependencies (depends_on_task_id);

CREATE FUNCTION dawnplane_guard_task_dependency() RETURNS trigger AS $$
BEGIN
    IF current_setting('transaction_isolation') <> 'serializable' THEN
        RAISE EXCEPTION 'task dependencies must be inserted in a serializable transaction';
    END IF;
    IF EXISTS (
        WITH RECURSIVE reachable(id) AS (
            SELECT NEW.depends_on_task_id
            UNION
            SELECT td.depends_on_task_id
            FROM dawnplane_task_dependencies AS td
            JOIN reachable ON td.task_id = reachable.id
            WHERE td.organization_id = NEW.organization_id
        )
        SELECT 1 FROM reachable WHERE id = NEW.task_id
    ) THEN
        RAISE EXCEPTION 'task dependency would create a cycle'
            USING ERRCODE = '23514', CONSTRAINT = 'dawnplane_task_dependencies_acyclic';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER dawnplane_task_dependencies_acyclic
    AFTER INSERT OR UPDATE ON dawnplane_task_dependencies
    FOR EACH ROW EXECUTE FUNCTION dawnplane_guard_task_dependency();

CREATE TABLE dawnplane_agent_sessions (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL,
    task_id UUID NOT NULL,
    agent_id UUID NOT NULL,
    runtime_session_id TEXT,
    -- SessionStatus: idle=0, running=1, closed=2, failed=3
    status INTEGER NOT NULL,
    location TEXT NOT NULL,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_active_at TIMESTAMPTZ,
    UNIQUE (agent_id, runtime_session_id),
    UNIQUE (task_id, agent_id, location),
    UNIQUE (organization_id, agent_id, id),
    FOREIGN KEY (organization_id, task_id) REFERENCES dawnplane_tasks(organization_id, id) ON DELETE RESTRICT,
    FOREIGN KEY (organization_id, agent_id) REFERENCES dawnplane_agents(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE dawnplane_agent_runs (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL,
    agent_id UUID NOT NULL,
    session_id UUID NOT NULL,
    -- RunStatus: queued=0, running=1, succeeded=2, failed=3, cancelled=4, reconciliation_pending=5
    status INTEGER NOT NULL,
    input JSONB NOT NULL DEFAULT '{}'::jsonb,
    output JSONB,
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    claim_id UUID,
    lease_expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    started_at TIMESTAMPTZ,
    finished_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (organization_id, agent_id, session_id)
        REFERENCES dawnplane_agent_sessions(organization_id, agent_id, id) ON DELETE RESTRICT
);

CREATE UNIQUE INDEX dawnplane_agent_runs_one_active_per_session_id_idx
    ON dawnplane_agent_runs (session_id)
    WHERE status IN (0, 1, 5);

CREATE INDEX dawnplane_agent_runs_agent_id_created_at_idx
    ON dawnplane_agent_runs (agent_id, created_at DESC);

CREATE INDEX dawnplane_agent_runs_session_id_idx ON dawnplane_agent_runs (session_id);
CREATE INDEX dawnplane_agent_runs_recovery_idx ON dawnplane_agent_runs (lease_expires_at, id)
    WHERE status IN (0, 1);

CREATE FUNCTION set_updated_at() RETURNS trigger AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER dawnplane_organizations_set_updated_at BEFORE UPDATE ON dawnplane_organizations
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_agents_set_updated_at BEFORE UPDATE ON dawnplane_agents
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_agent_runtimes_set_updated_at BEFORE UPDATE ON dawnplane_agent_runtimes
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_users_set_updated_at BEFORE UPDATE ON dawnplane_users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_user_credentials_set_updated_at BEFORE UPDATE ON dawnplane_user_credentials
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_projects_set_updated_at BEFORE UPDATE ON dawnplane_projects
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_conversations_set_updated_at BEFORE UPDATE ON dawnplane_conversations
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_tasks_set_updated_at BEFORE UPDATE ON dawnplane_tasks
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_agent_sessions_set_updated_at BEFORE UPDATE ON dawnplane_agent_sessions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
CREATE TRIGGER dawnplane_agent_runs_set_updated_at BEFORE UPDATE ON dawnplane_agent_runs
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
