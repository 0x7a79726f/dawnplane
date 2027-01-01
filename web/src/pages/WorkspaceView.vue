<script setup lang="ts">
import { inject } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import RequestState from "@/components/RequestState.vue";
import ElevatedPanel from "@/components/basic/ElevatedPanel.vue";
import Notice from "@/components/basic/Notice.vue";
import { workspaceKey } from "@/stores/workspace";

const { t } = useI18n();
const route = useRoute();
const { organizationId, organization, loading, failure, refresh } =
    inject(workspaceKey)!;
</script>

<template>
    <main id="main" class="min-w-0">
        <RequestState
            v-if="loading || failure"
            :loading="loading"
            :loading-message="t('workspace.loading')"
            :failure="failure"
            :back-to="organizationId ? { name: 'organizations' } : undefined"
            :back-label="t('notFound.back')"
            @retry="refresh"
        />
        <ElevatedPanel
            v-else-if="organizationId"
            as="section"
            class="mx-2 mb-2 h-[calc(100vh_-_4rem_-_0.5rem)] overflow-y-auto p-4 shadow-xl"
        >
            <Notice v-if="organization?.is_archived" class="mb-5">
                {{ t("workspace.archivedNotice") }}
            </Notice>
            <RouterView v-slot="{ Component }">
                <component :is="Component" :key="route.path" />
            </RouterView>
        </ElevatedPanel>
    </main>
</template>
