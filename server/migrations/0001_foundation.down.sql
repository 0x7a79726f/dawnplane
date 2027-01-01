DROP TRIGGER IF EXISTS dawnplane_user_credentials_set_updated_at ON dawnplane_user_credentials;
DROP TRIGGER IF EXISTS dawnplane_agent_runs_set_updated_at ON dawnplane_agent_runs;
DROP TRIGGER IF EXISTS dawnplane_agent_sessions_set_updated_at ON dawnplane_agent_sessions;
DROP TRIGGER IF EXISTS dawnplane_tasks_set_updated_at ON dawnplane_tasks;
DROP TRIGGER IF EXISTS dawnplane_conversations_set_updated_at ON dawnplane_conversations;
DROP TRIGGER IF EXISTS dawnplane_projects_set_updated_at ON dawnplane_projects;
DROP TRIGGER IF EXISTS dawnplane_users_set_updated_at ON dawnplane_users;
DROP TRIGGER IF EXISTS dawnplane_agents_set_updated_at ON dawnplane_agents;
DROP TRIGGER IF EXISTS dawnplane_agent_runtimes_set_updated_at ON dawnplane_agent_runtimes;
DROP TRIGGER IF EXISTS dawnplane_organizations_set_updated_at ON dawnplane_organizations;

DROP FUNCTION IF EXISTS set_updated_at();

DROP TABLE IF EXISTS dawnplane_agent_runs;
DROP TABLE IF EXISTS dawnplane_agent_sessions;
DROP TABLE IF EXISTS dawnplane_refresh_tokens;
DROP TABLE IF EXISTS dawnplane_user_credentials;
DROP TABLE IF EXISTS dawnplane_task_dependencies;
DROP FUNCTION IF EXISTS dawnplane_guard_task_dependency();
DROP TABLE IF EXISTS dawnplane_tasks;
DROP TABLE IF EXISTS dawnplane_projects;
DROP TABLE IF EXISTS dawnplane_message_mentions;
DROP TABLE IF EXISTS dawnplane_messages;
DROP TABLE IF EXISTS dawnplane_conversations;

ALTER TABLE IF EXISTS dawnplane_agents
    DROP CONSTRAINT IF EXISTS dawnplane_agents_actor_id_fkey;
ALTER TABLE IF EXISTS dawnplane_users
    DROP CONSTRAINT IF EXISTS dawnplane_users_actor_id_fkey;

DROP TABLE IF EXISTS dawnplane_actors;
DROP TABLE IF EXISTS dawnplane_agents;
DROP TABLE IF EXISTS dawnplane_agent_runtimes;
DROP TABLE IF EXISTS dawnplane_organization_users;
DROP TABLE IF EXISTS dawnplane_organizations;
DROP TABLE IF EXISTS dawnplane_users;
