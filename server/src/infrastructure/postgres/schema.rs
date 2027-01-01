// Fixed SQL identifiers only; queries bind all values as parameters.
pub mod tables {
    pub const ACTORS: &str = "dawnplane_actors";
    pub const AGENT_RUNS: &str = "dawnplane_agent_runs";
    pub const AGENT_RUNTIMES: &str = "dawnplane_agent_runtimes";
    pub const AGENT_SESSIONS: &str = "dawnplane_agent_sessions";
    pub const AGENTS: &str = "dawnplane_agents";
    pub const APALIS_JOBS: &str = "apalis.jobs";
    pub const CONVERSATIONS: &str = "dawnplane_conversations";
    pub const MESSAGE_MENTIONS: &str = "dawnplane_message_mentions";
    pub const MESSAGES: &str = "dawnplane_messages";
    pub const ORGANIZATION_USERS: &str = "dawnplane_organization_users";
    pub const ORGANIZATIONS: &str = "dawnplane_organizations";
    pub const PROJECTS: &str = "dawnplane_projects";
    pub const REFRESH_TOKENS: &str = "dawnplane_refresh_tokens";
    pub const TASK_DEPENDENCIES: &str = "dawnplane_task_dependencies";
    pub const TASKS: &str = "dawnplane_tasks";
    pub const USER_CREDENTIALS: &str = "dawnplane_user_credentials";
    pub const USERS: &str = "dawnplane_users";
}

pub mod columns {
    pub const ACTOR_ID: &str = "actor_id";
    pub const AGENT_ID: &str = "agent_id";
    pub const AGENT_RUNTIME_ID: &str = "agent_runtime_id";
    pub const ASSIGNEE_AGENT_ID: &str = "assignee_agent_id";
    pub const ATTEMPTS: &str = "attempts";
    pub const CLAIM_ID: &str = "claim_id";
    pub const CONFIG: &str = "config";
    pub const CONTENT: &str = "content";
    pub const CONTENT_TSV: &str = "content_tsv";
    pub const CONVERSATION_ID: &str = "conversation_id";
    pub const CREATED_AT: &str = "created_at";
    pub const CREATED_BY_ACTOR_ID: &str = "created_by_actor_id";
    pub const DEPENDS_ON_TASK_ID: &str = "depends_on_task_id";
    pub const DESCRIPTION: &str = "description";
    pub const EMAIL: &str = "email";
    pub const ENABLED: &str = "enabled";
    pub const ERROR: &str = "error";
    pub const EXPIRES_AT: &str = "expires_at";
    pub const FINISHED_AT: &str = "finished_at";
    pub const ID: &str = "id";
    pub const INPUT: &str = "input";
    pub const IS_ARCHIVED: &str = "is_archived";
    pub const JOB_TYPE: &str = "job_type";
    pub const KIND: &str = "kind";
    pub const LAST_ACTIVE_AT: &str = "last_active_at";
    pub const LEASE_EXPIRES_AT: &str = "lease_expires_at";
    pub const LOCATION: &str = "location";
    pub const NAME: &str = "name";
    pub const ORGANIZATION_ID: &str = "organization_id";
    pub const OUTPUT: &str = "output";
    pub const PARENT_MESSAGE_ID: &str = "parent_message_id";
    pub const PARENT_TASK_ID: &str = "parent_task_id";
    pub const PASSWORD_HASH: &str = "password_hash";
    pub const PROJECT_ID: &str = "project_id";
    pub const REVOKED_AT: &str = "revoked_at";
    pub const ROLE: &str = "role";
    pub const RUNTIME_SESSION_ID: &str = "runtime_session_id";
    pub const SENDER_ID: &str = "sender_id";
    pub const SESSION_ID: &str = "session_id";
    pub const STARTED_AT: &str = "started_at";
    pub const STATUS: &str = "status";
    pub const TASK_ID: &str = "task_id";
    pub const TITLE: &str = "title";
    pub const TOKEN_HASH: &str = "token_hash";
    pub const USER_ID: &str = "user_id";
}
