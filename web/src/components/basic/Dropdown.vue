<script setup lang="ts">
import { onClickOutside } from "@vueuse/core";
import {
    ref,
    useId,
    type ButtonHTMLAttributes,
    type HTMLAttributes,
} from "vue";
import ElevatedPanel from "@/components/basic/ElevatedPanel.vue";

withDefaults(
    defineProps<{
        direction?: "up" | "down";
        triggerAttrs?: ButtonHTMLAttributes;
        panelAttrs?: HTMLAttributes;
    }>(),
    { direction: "down" },
);

const open = defineModel<boolean>({ default: false });
const root = ref<HTMLElement>();
const trigger = ref<HTMLButtonElement>();
const panelId = useId();

onClickOutside(root, () => (open.value = false));

function onEscape(event: KeyboardEvent) {
    if (!open.value || event.defaultPrevented) {
        return;
    }
    event.stopPropagation();
    open.value = false;
    trigger.value?.focus();
}
</script>

<template>
    <div ref="root" class="relative" @keydown.esc="onEscape">
        <button
            ref="trigger"
            v-bind="triggerAttrs"
            class="px-2 py-1.5 flex items-center gap-2 rounded-lg bg-button hover:bg-button-hover forced-colors:border text-sm transition-colors duration-200"
            type="button"
            :aria-expanded="open"
            :aria-controls="panelId"
            @click="open = !open"
        >
            <slot name="trigger" :open="open" />
        </button>
        <Transition name="dropdown">
            <ElevatedPanel
                v-show="open"
                v-bind="panelAttrs"
                :id="panelId"
                :inert="!open"
                :data-direction="direction"
                class="absolute right-0 z-20 bg-surface-0 shadow-lg forced-colors:border"
                :class="
                    direction === 'up' ? 'bottom-full mb-2' : 'top-full mt-2'
                "
            >
                <slot />
            </ElevatedPanel>
        </Transition>
    </div>
</template>

<style scoped>
.dropdown-enter-active,
.dropdown-leave-active {
    transition:
        opacity 140ms ease,
        transform 140ms ease;
}

.dropdown-enter-from,
.dropdown-leave-to {
    opacity: 0;
    transform: translateY(-4px);
}

[data-direction="up"].dropdown-enter-from,
[data-direction="up"].dropdown-leave-to {
    transform: translateY(4px);
}

@media (prefers-reduced-motion: reduce) {
    .dropdown-enter-active,
    .dropdown-leave-active {
        transition: none;
    }
}
</style>
