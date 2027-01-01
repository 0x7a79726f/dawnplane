<script setup lang="ts">
import { useColorMode } from "@vueuse/core";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import TabSwitcher from "@/components/basic/TabSwitcher.vue";

defineProps<{ raised?: boolean }>();

const { t } = useI18n();

const themes = [
    {
        value: "system",
        labelKey: "theme.system",
        icon: "mdi:monitor",
    },
    {
        value: "light",
        labelKey: "theme.light",
        icon: "mdi:white-balance-sunny",
    },
    {
        value: "dark",
        labelKey: "theme.dark",
        icon: "mdi:weather-night",
    },
] as const;

type Theme = (typeof themes)[number]["value"];

const themeTabs = computed(() =>
    themes.map(({ value, labelKey, icon }) => ({
        value,
        label: t(labelKey),
        icon,
    })),
);

const colorMode = useColorMode({
    selector: "html",
    attribute: "data-theme",
    storageKey: "dawnplane-theme",
    initialValue: "auto",
    emitAuto: true,
});

const theme = computed<Theme>({
    get: () =>
        colorMode.value === "light" || colorMode.value === "dark"
            ? colorMode.value
            : "system",
    set: (value) => {
        colorMode.value = value === "system" ? "auto" : value;
    },
});
</script>

<template>
    <TabSwitcher
        v-model="theme"
        mode="selection"
        :raised="raised"
        :label="t('theme.appearance')"
        :tabs="themeTabs"
    />
</template>
