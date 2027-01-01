<script setup lang="ts">
import { useI18n } from "vue-i18n";

const { t } = useI18n();
</script>

<template>
    <main id="main" class="mx-auto max-w-xl px-4 py-12">
        <p role="status" class="text-muted">
            {{ t("common.restoringSession") }}
        </p>
    </main>
</template>
