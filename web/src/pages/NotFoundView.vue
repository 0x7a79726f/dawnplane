<script setup lang="ts">
import { useI18n } from "vue-i18n";
import Eyebrow from "@/components/basic/Eyebrow.vue";
import PageTitle from "@/components/basic/PageTitle.vue";
import TextLink from "@/components/basic/TextLink.vue";

const { t } = useI18n();
</script>

<template>
    <main id="main" class="mx-auto max-w-xl space-y-4 px-4 py-12">
        <Eyebrow>{{ t("notFound.eyebrow") }}</Eyebrow>
        <PageTitle>{{ t("notFound.title") }}</PageTitle>
        <TextLink :to="{ name: 'organizations' }">
            {{ t("notFound.back") }}
        </TextLink>
    </main>
</template>
