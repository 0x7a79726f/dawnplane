import type {
    Agent,
    AgentRuntime,
    Member,
    Organization,
    Project,
    Task,
} from "@/api/models";
import type { Translate } from "@/i18n";

export interface ResourceTypes {
    organizations: Organization;
    projects: Project;
    tasks: Task;
    agents: Agent;
    "agent-runtimes": AgentRuntime;
    members: Member;
}

export type ResourceKind = keyof ResourceTypes;
export type ResourceRecord = ResourceTypes[ResourceKind];
export type ResourceMode = "list" | "detail" | "create" | "edit";

export const resources = {
    organizations: {
        titleKey: "resources.organizations.title",
        singularKey: "resources.organizations.singular",
        descriptionKey: "resources.organizations.description",
        archive: true,
    },
    projects: {
        titleKey: "resources.projects.title",
        singularKey: "resources.projects.singular",
        descriptionKey: "resources.projects.description",
        archive: true,
    },
    tasks: {
        titleKey: "resources.tasks.title",
        singularKey: "resources.tasks.singular",
        descriptionKey: "resources.tasks.description",
        archive: true,
    },
    agents: {
        titleKey: "resources.agents.title",
        singularKey: "resources.agents.singular",
        descriptionKey: "resources.agents.description",
        archive: true,
    },
    "agent-runtimes": {
        titleKey: "resources.agentRuntimes.title",
        singularKey: "resources.agentRuntimes.singular",
        descriptionKey: "resources.agentRuntimes.description",
        archive: false,
    },
    members: {
        titleKey: "resources.members.title",
        singularKey: "resources.members.singular",
        descriptionKey: "resources.members.description",
        archive: false,
    },
} satisfies Record<
    ResourceKind,
    {
        titleKey: string;
        singularKey: string;
        descriptionKey: string;
        archive: boolean;
    }
>;

export function organizationPath(organizationId: string): string {
    return `/organizations/${encodeURIComponent(organizationId)}`;
}

export function collectionPaths(
    kind: ResourceKind,
    organizationId = "",
    projectId = "",
) {
    if (kind === "organizations") {
        return { api: "/organizations", page: "/organizations" };
    }
    const organization = organizationPath(organizationId);
    if (kind === "tasks") {
        const project = `/projects/${encodeURIComponent(projectId)}`;
        return {
            api: `${project}/tasks`,
            page: `${organization}${project}/tasks`,
        };
    }
    return { api: `${organization}/${kind}`, page: `${organization}/${kind}` };
}

export function recordName(record: ResourceRecord): string {
    return "title" in record ? record.title : record.name;
}

export function isArchived(record: ResourceRecord): boolean {
    return "is_archived" in record && record.is_archived;
}

export function recordSummary(record: ResourceRecord, t: Translate): string {
    if ("title" in record) {
        return record.description || t("common.noDescription");
    }
    if ("email" in record) {
        return record.email;
    }
    if ("location" in record) {
        return record.location;
    }
    if ("kind" in record) {
        return record.config.base_url;
    }
    if ("description" in record) {
        return record.description || t("common.noDescription");
    }
    return "";
}

export function recordStatus(record: ResourceRecord, t: Translate): string {
    if (isArchived(record)) {
        return t("common.archived");
    }
    if ("status" in record) {
        return t(`taskStatus.${record.status}`);
    }
    if ("role" in record) {
        return t(`roles.${record.role}`);
    }
    if ("enabled" in record) {
        return record.enabled ? t("common.enabled") : t("common.disabled");
    }
    if ("kind" in record) {
        return t("common.openCode");
    }
    return "";
}
