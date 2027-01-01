export interface User {
    id: string;
    actor_id: string;
    name: string;
    email: string;
}

export interface Tokens {
    access_token: string;
    refresh_token?: string;
    token_type: string;
    expires_in: number;
}

export type SessionResponse = Tokens & { user: User };
export type Role = 0 | 1 | 2;
export type TaskStatus = 0 | 1 | 2 | 3 | 4 | 5;

export interface Organization {
    id: string;
    name: string;
    is_archived: boolean;
}

export interface Member extends User {
    organization_id: string;
    role: Role;
}

export interface Project {
    id: string;
    organization_id: string;
    name: string;
    location: string;
    is_archived: boolean;
}

export interface Task {
    id: string;
    organization_id: string;
    project_id: string;
    conversation_id: string;
    parent_task_id: string | null;
    title: string;
    description: string;
    status: TaskStatus;
    assignee_agent_id: string | null;
    location: string | null;
    metadata: unknown;
    is_archived: boolean;
    completed_at: string | null;
}

export interface Agent {
    id: string;
    organization_id: string;
    agent_runtime_id: string;
    name: string;
    description: string;
    config: { agent?: string | null };
    enabled: boolean;
    is_archived: boolean;
}

export interface AgentRuntime {
    id: string;
    organization_id: string;
    name: string;
    kind: "opencode";
    config: { base_url: string };
}

export const roles: readonly Role[] = [0, 1, 2];
export const taskStatuses: readonly TaskStatus[] = [0, 1, 2, 3, 4, 5];
