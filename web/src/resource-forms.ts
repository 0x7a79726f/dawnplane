import {
    roles,
    taskStatuses,
    type Agent,
    type AgentRuntime,
    type Role,
    type Task,
} from "@/api/models";
import type { Translate } from "@/i18n";
import type { ResourceKind, ResourceRecord } from "@/resources";

export type FieldValue = string | number | boolean;
export interface FieldChoice {
    value: string | number;
    label?: string;
    labelKey?: string;
}
export interface Field {
    key: string;
    labelKey: string;
    type?:
        "email" | "url" | "textarea" | "select" | "checkbox" | "json" | "uuid";
    required?: boolean;
    hintKey?: string;
    choices?: FieldChoice[];
    advanced?: boolean;
    mono?: boolean;
    preserveWhitespace?: boolean;
}

export interface FormChoices {
    agents: Agent[];
    runtimes: AgentRuntime[];
    tasks: Task[];
}

const name: Field = { key: "name", labelKey: "fields.name", required: true };
const description: Field = {
    key: "description",
    labelKey: "fields.description",
    type: "textarea",
    preserveWhitespace: true,
};
const location: Field = {
    key: "location",
    labelKey: "fields.location",
    mono: true,
};
const nullableTaskFields = ["location", "parent_task_id", "assignee_agent_id"];
export const uuidPattern =
    "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}";
const uuid = new RegExp(`^${uuidPattern}$`);

export function formFields(
    kind: ResourceKind,
    existing: ResourceRecord | undefined,
    role: Role | undefined,
    choices: FormChoices,
): Field[] {
    switch (kind) {
        case "organizations":
            return [name];
        case "projects":
            return [
                name,
                {
                    ...location,
                    required: true,
                    hintKey: "hints.location",
                },
            ];
        case "tasks":
            return [
                {
                    key: "title",
                    labelKey: "fields.title",
                    required: true,
                },
                description,
                {
                    key: "status",
                    labelKey: "fields.status",
                    type: "select",
                    choices: taskStatuses.map((status) => ({
                        value: status,
                        labelKey: `taskStatus.${status}`,
                    })),
                },
                {
                    key: "assignee_agent_id",
                    labelKey: "fields.assignee",
                    type: "select",
                    choices: [
                        { value: "", labelKey: "choices.unassigned" },
                        ...choices.agents
                            .filter(
                                (agent) =>
                                    !agent.is_archived ||
                                    (existing &&
                                        "assignee_agent_id" in existing &&
                                        existing.assignee_agent_id ===
                                            agent.id),
                            )
                            .map((agent) => ({
                                value: agent.id,
                                label: agent.name,
                            })),
                    ],
                },
                {
                    ...location,
                    labelKey: "fields.locationOverride",
                    advanced: true,
                    hintKey: "hints.locationOverride",
                },
                {
                    key: "parent_task_id",
                    labelKey: "fields.parentTask",
                    type: "uuid",
                    mono: true,
                    advanced: true,
                    hintKey: "hints.parentTask",
                    choices: choices.tasks
                        .filter(
                            (task) =>
                                task.id !== existing?.id && !task.is_archived,
                        )
                        .map((task) => ({ value: task.id, label: task.title })),
                },
                ...(!existing
                    ? [
                          {
                              key: "conversation_id",
                              labelKey: "fields.conversationId",
                              type: "uuid",
                              mono: true,
                              advanced: true,
                              hintKey: "hints.conversation",
                          } as const,
                      ]
                    : []),
                {
                    key: "metadata",
                    labelKey: "fields.metadata",
                    type: "json",
                    mono: true,
                    advanced: true,
                },
            ];
        case "agents":
            return [
                name,
                description,
                {
                    key: "agent_runtime_id",
                    labelKey: "fields.runtime",
                    type: "select",
                    required: true,
                    choices: [
                        { value: "", labelKey: "choices.chooseRuntime" },
                        ...choices.runtimes.map((runtime) => ({
                            value: runtime.id,
                            label: runtime.name,
                        })),
                    ],
                },
                {
                    key: "agent",
                    labelKey: "fields.agent",
                    hintKey: "hints.agent",
                },
                {
                    key: "enabled",
                    labelKey: "fields.enabled",
                    type: "checkbox",
                },
            ];
        case "agent-runtimes":
            return [
                name,
                {
                    key: "kind",
                    labelKey: "fields.kind",
                    type: "select",
                    choices: [
                        { value: "opencode", labelKey: "common.openCode" },
                    ],
                },
                {
                    key: "base_url",
                    labelKey: "fields.baseUrl",
                    type: "url",
                    required: true,
                    mono: true,
                    hintKey: "hints.baseUrl",
                },
            ];
        case "members":
            return [
                ...(!existing
                    ? [
                          name,
                          {
                              key: "email",
                              labelKey: "fields.email",
                              type: "email",
                              required: true,
                          } as const,
                      ]
                    : []),
                {
                    key: "role",
                    labelKey: "fields.role",
                    type: "select",
                    choices: roles
                        .filter((value) => value !== 2 || role === 2)
                        .map((value) => ({
                            value,
                            labelKey: `roles.${value}`,
                        })),
                },
            ];
    }
}

export function initialValues(
    kind: ResourceKind,
    fields: Field[],
    record?: ResourceRecord,
) {
    const defaults = {
        status: 0,
        enabled: true,
        role: 0,
        kind: "opencode",
        metadata: {},
    };
    const values: Record<string, unknown> = { ...defaults, ...record };
    if (record && "config" in record) {
        Object.assign(values, record.config);
    }
    return Object.fromEntries(
        fields.map(({ key }) => [
            key,
            kind === "tasks" && key === "metadata"
                ? (JSON.stringify(values[key], null, 2) ?? "{}")
                : (values[key] ?? ""),
        ]),
    ) as Record<string, FieldValue>;
}

export function formPayload(
    kind: ResourceKind,
    fields: Field[],
    values: Record<string, FieldValue>,
    translate: Translate,
    baseline?: Record<string, FieldValue>,
): Record<string, unknown> {
    const body: Record<string, unknown> = {};
    for (const {
        key,
        labelKey,
        type,
        required,
        preserveWhitespace,
    } of fields) {
        const raw = values[key];
        if (raw === undefined || (baseline && raw === baseline[key])) {
            continue;
        }
        const value =
            typeof raw === "string" && !preserveWhitespace ? raw.trim() : raw;
        const field = translate(labelKey);
        if (required && value === "") {
            throw new Error(translate("forms.required", { field }));
        }
        if (type === "uuid" && value !== "") {
            if (!uuid.test(String(value))) {
                throw new Error(translate("forms.uuid", { field }));
            }
        }
        if (type === "json") {
            try {
                const parsed: unknown = JSON.parse(String(value));
                if (parsed === null) {
                    throw new Error("null metadata");
                }
                body[key] = parsed;
            } catch {
                throw new Error(translate("forms.json", { field }));
            }
        } else if (key === "agent") {
            body.config = value === "" ? {} : { agent: value };
        } else if (key === "base_url") {
            if (!/^https?:\/\//i.test(String(value))) {
                throw new Error(translate("forms.url"));
            }
            body.config = { base_url: value };
        } else if (kind === "tasks" && nullableTaskFields.includes(key)) {
            body[key] = value === "" ? null : value;
        } else if (key !== "conversation_id" || value !== "") {
            body[key] = value;
        }
    }
    return body;
}
