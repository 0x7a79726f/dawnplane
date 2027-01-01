<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import PageTitle from "@/components/basic/PageTitle.vue";
import TextLink from "@/components/basic/TextLink.vue";
import AuthForm from "@/pages/AuthForm.vue";
import AuthLayout from "@/pages/AuthLayout.vue";

const { t } = useI18n();
const route = useRoute();
</script>

<template>
    <AuthLayout>
        <PageTitle>{{ t("auth.loginTitle") }}</PageTitle>
        <AuthForm mode="login" />
        <p class="text-center text-sm text-muted">
            {{ t("auth.newPrompt") }}
            <TextLink :to="{ name: 'signup', query: route.query }">
                {{ t("auth.createAccountLink") }}
            </TextLink>
        </p>
    </AuthLayout>
</template>
