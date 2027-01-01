<script setup lang="ts">
import { RouterLink, type RouteLocationRaw } from "vue-router";

defineProps<{ to?: RouteLocationRaw }>();
</script>

<template>
    <component
        :is="to === undefined ? 'button' : RouterLink"
        :type="to === undefined ? 'button' : undefined"
        :to="to"
        class="text-accent underline decoration-current/40 underline-offset-3 transition-colors duration-200 hover:decoration-current"
    >
        <slot />
    </component>
</template>
