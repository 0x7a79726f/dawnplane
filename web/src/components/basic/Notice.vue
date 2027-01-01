<script setup lang="ts">
withDefaults(defineProps<{ as?: "p" | "div"; error?: boolean }>(), { as: "p" });
</script>

<template>
    <component
        :is="as"
        class="rounded-lg p-4 text-sm"
        :class="
            error
                ? 'bg-danger-surface text-danger'
                : 'bg-surface-1 text-content'
        "
    >
        <slot />
    </component>
</template>
