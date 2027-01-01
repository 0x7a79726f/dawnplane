<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { Project } from "@/api/models";
import {
    isArchived,
    recordName,
    type ResourceKind,
    type ResourceMode,
    type ResourceRecord,
} from "@/resources";
import Button from "@/components/basic/Button.vue";
import Eyebrow from "@/components/basic/Eyebrow.vue";
import PageTitle from "@/components/basic/PageTitle.vue";
import TextLink from "@/components/basic/TextLink.vue";

const props = defineProps<{
    kind: ResourceKind;
    mode: ResourceMode;
    title: string;
    singular: string;
    record?: ResourceRecord;
    project?: Project;
    listPath: string;
    detailPath: string;
    canEdit: boolean;
    deleteLabel: string;
}>();
const emit = defineEmits<{ delete: [] }>();
const { t } = useI18n();

const heading = computed(() => {
    if (props.mode === "create") {
        return props.kind === "members"
            ? t("view.addMemberRecord")
            : t("actions.createResource", { resource: props.singular });
    }
    if (props.mode === "edit") {
        return t("actions.editResource", { resource: props.singular });
    }
    return props.record && recordName(props.record);
});
</script>

<template>
    <nav
        :aria-label="t('view.breadcrumb')"
        class="flex flex-wrap items-center gap-2 text-sm text-muted"
    >
        <TextLink :to="listPath">
            {{
                kind === "tasks"
                    ? project?.name || t("common.projectFallback")
                    : title
            }}
        </TextLink>
        <template v-if="mode === 'edit' && record">
            <span aria-hidden="true">/</span>
            <TextLink :to="detailPath">{{ recordName(record) }}</TextLink>
        </template>
    </nav>
    <div class="flex flex-wrap items-start justify-between gap-4">
        <div class="min-w-0 space-y-2">
            <Eyebrow>
                {{
                    kind === "organizations" && mode !== "create"
                        ? t("view.organizationSettings")
                        : singular
                }}
            </Eyebrow>
            <PageTitle>{{ heading }}</PageTitle>
            <span
                v-if="record && isArchived(record)"
                class="inline-block rounded-full bg-surface-1 px-2.5 py-1 text-xs font-medium"
            >
                {{ t("common.archived") }}
            </span>
        </div>
        <div
            v-if="mode === 'detail' && record && canEdit"
            class="flex flex-wrap gap-2"
        >
            <Button :to="`${detailPath}/edit`">
                {{
                    kind === "members"
                        ? t("actions.editRole")
                        : t("actions.edit")
                }}
            </Button>
            <Button
                v-if="!isArchived(record)"
                variant="danger"
                @click="emit('delete')"
            >
                {{ deleteLabel }}
            </Button>
        </div>
    </div>
</template>
