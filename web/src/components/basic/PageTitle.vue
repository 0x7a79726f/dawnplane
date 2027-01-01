<script setup lang="ts">
withDefaults(defineProps<{ as?: "h1" | "span" }>(), { as: "h1" });
</script>

<template>
    <component :is="as" class="page-title">
        <slot />
    </component>
</template>

<style scoped>
@reference "../../style.css";

@layer components {
    .page-title {
        @apply font-display text-3xl font-semibold break-words sm:text-4xl;
    }
}
</style>
