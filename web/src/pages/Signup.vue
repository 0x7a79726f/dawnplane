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
        <PageTitle>{{ t("auth.signupTitle") }}</PageTitle>
        <AuthForm mode="signup" />
        <p class="text-center text-sm text-muted">
            {{ t("auth.hasAccountPrompt") }}
            <TextLink :to="{ name: 'login', query: route.query }">
                {{ t("auth.loginAction") }}
            </TextLink>
        </p>
    </AuthLayout>
</template>
