<script setup lang="ts">
withDefaults(defineProps<{ as?: "p" | "span" }>(), { as: "p" });
</script>

<template>
    <component
        :is="as"
        class="text-xs font-semibold tracking-widest text-accent uppercase"
    >
        <slot />
    </component>
</template>
