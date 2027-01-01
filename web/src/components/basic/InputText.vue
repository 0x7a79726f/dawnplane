<script setup lang="ts">
const value = defineModel<string>({ required: true });
</script>

<template>
    <input
        v-model="value"
        class="w-full rounded-lg bg-field px-3 py-2 text-content inset-shadow-sm forced-colors:border"
    />
</template>
