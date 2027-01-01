<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { ResourceRecord } from "@/resources";
import ElevatedPanel from "@/components/basic/ElevatedPanel.vue";

const props = defineProps<{ record: ResourceRecord }>();
const { t, locale } = useI18n();

interface Detail {
    label: string;
    value: string;
    mono?: boolean;
    preformatted?: boolean;
}

const details = computed<Detail[]>(() => {
    const record = props.record;
    const id = { label: t("details.id"), value: record.id, mono: true };
    if ("title" in record) {
        return [
            {
                label: t("details.description"),
                value: record.description || t("common.noDescription"),
            },
            {
                label: t("details.status"),
                value: t(`taskStatus.${record.status}`),
            },
            {
                label: t("details.assignee"),
                value: record.assignee_agent_id || t("common.unassigned"),
                mono: Boolean(record.assignee_agent_id),
            },
            {
                label: t("details.location"),
                value: record.location || t("details.inheritsProjectLocation"),
                mono: Boolean(record.location),
            },
            {
                label: t("details.parentTask"),
                value: record.parent_task_id || t("common.none"),
                mono: Boolean(record.parent_task_id),
            },
            {
                label: t("details.conversationId"),
                value: record.conversation_id,
                mono: true,
            },
            ...(record.completed_at
                ? [
                      {
                          label: t("details.completed"),
                          value: new Date(record.completed_at).toLocaleString(
                              locale.value,
                          ),
                      },
                  ]
                : []),
            {
                label: t("details.metadata"),
                value: JSON.stringify(record.metadata, null, 2) ?? "—",
                mono: true,
                preformatted: true,
            },
            id,
        ];
    }
    if ("email" in record) {
        return [
            { label: t("details.email"), value: record.email },
            { label: t("details.role"), value: t(`roles.${record.role}`) },
            id,
        ];
    }
    if ("kind" in record) {
        return [
            { label: t("details.runtimeKind"), value: t("common.openCode") },
            {
                label: t("details.baseUrl"),
                value: record.config.base_url,
                mono: true,
            },
            id,
        ];
    }
    if ("agent_runtime_id" in record) {
        return [
            {
                label: t("details.description"),
                value: record.description || t("common.noDescription"),
            },
            {
                label: t("details.agentRuntimeId"),
                value: record.agent_runtime_id,
                mono: true,
            },
            {
                label: t("details.openCodeAgent"),
                value: record.config.agent || t("details.serverDefault"),
            },
            {
                label: t("details.status"),
                value: record.enabled
                    ? t("common.enabled")
                    : t("common.disabled"),
            },
            id,
        ];
    }
    if ("location" in record) {
        return [
            {
                label: t("details.location"),
                value: record.location,
                mono: true,
            },
            id,
        ];
    }
    return [id];
});
</script>

<template>
    <ElevatedPanel as="dl" class="grid gap-1">
        <div
            v-for="field in details"
            :key="field.label"
            class="grid gap-1 px-4 py-3 text-sm sm:grid-cols-[10rem_minmax(0,1fr)] sm:gap-4 sm:px-5"
        >
            <dt class="font-medium text-muted">{{ field.label }}</dt>
            <dd
                class="min-w-0 whitespace-pre-wrap wrap-anywhere"
                :class="{ 'font-mono': field.mono }"
            >
                <pre
                    v-if="field.preformatted"
                    class="overflow-auto rounded-lg bg-surface-1 p-3"
                    >{{ field.value }}</pre>
                <template v-else>{{ field.value }}</template>
            </dd>
        </div>
    </ElevatedPanel>
</template>
