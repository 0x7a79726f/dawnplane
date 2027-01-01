<script setup lang="ts">
import { useI18n } from "vue-i18n";
import type { RouteLocationRaw } from "vue-router";
import Button from "@/components/basic/Button.vue";
import Notice from "@/components/basic/Notice.vue";
import PageTitle from "@/components/basic/PageTitle.vue";
import TextLink from "@/components/basic/TextLink.vue";

defineProps<{
    loading: boolean;
    loadingMessage: string;
    failure?: { title: string; message: string };
    backTo?: RouteLocationRaw;
    backLabel?: string;
}>();

defineEmits<{ retry: [] }>();

const { t } = useI18n();
</script>

<template>
    <Notice v-if="loading" role="status">{{ loadingMessage }}</Notice>
    <div v-else-if="failure" class="space-y-4">
        <PageTitle>{{ failure.title }}</PageTitle>
        <Notice error role="alert">{{ failure.message }}</Notice>
        <div class="flex flex-wrap items-center gap-3">
            <Button @click="$emit('retry')">
                {{ t("actions.tryAgain") }}
            </Button>
            <TextLink v-if="backTo" :to="backTo">
                {{ backLabel }}
            </TextLink>
        </div>
    </div>
</template>
