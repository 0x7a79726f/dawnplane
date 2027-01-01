<script setup lang="ts" generic="Value extends string | number">
import { Icon } from "@iconify/vue";
import { computed, ref, useId, watch } from "vue";
import Dropdown from "@/components/basic/Dropdown.vue";

const props = defineProps<{
    label: string;
    options: readonly { value: Value; label: string }[];
    placeholder?: string;
    disabled?: boolean;
    direction?: "up" | "down";
}>();
const value = defineModel<Value>({ required: true });
const open = ref(false);
const activeIndex = ref(-1);
const id = useId();
const selectedIndex = computed(() =>
    props.options.findIndex((option) => option.value === value.value),
);
const disabled = computed(() => props.disabled || !props.options.length);
const activeId = computed(() =>
    open.value && props.options[activeIndex.value]
        ? `${id}-${activeIndex.value}`
        : undefined,
);

watch(open, (isOpen) => {
    if (isOpen) {
        activeIndex.value = Math.max(selectedIndex.value, 0);
    }
});
watch(disabled, (isDisabled) => {
    if (isDisabled) {
        open.value = false;
    }
});
watch(
    activeId,
    (optionId) => {
        if (optionId) {
            document
                .getElementById(optionId)
                ?.scrollIntoView({ block: "nearest" });
        }
    },
    { flush: "post" },
);

function select(index: number) {
    const option = props.options[index];
    if (option) {
        value.value = option.value;
    }
    open.value = false;
}

function onKeyDown(event: KeyboardEvent) {
    switch (event.key) {
        case "ArrowDown":
        case "ArrowUp": {
            event.preventDefault();
            if (!open.value) {
                open.value = true;
                return;
            }
            const offset = event.key === "ArrowDown" ? 1 : -1;
            activeIndex.value = Math.max(
                0,
                Math.min(activeIndex.value + offset, props.options.length - 1),
            );
            break;
        }
        case "Home":
        case "End":
            if (!open.value) {
                return;
            }
            event.preventDefault();
            activeIndex.value =
                event.key === "Home" ? 0 : props.options.length - 1;
            break;
        case "Enter":
        case " ":
            if (!open.value) {
                return;
            }
            event.preventDefault();
            select(activeIndex.value);
            break;
    }
}
</script>

<template>
    <Dropdown
        v-model="open"
        :direction="direction"
        :trigger-attrs="{
            class: 'w-full justify-between text-content inset-shadow-sm disabled:opacity-50',
            role: 'combobox',
            'aria-label': label,
            'aria-activedescendant': activeId,
            disabled,
            onKeydown: onKeyDown,
            onClick: (event) =>
                (event.currentTarget as HTMLButtonElement).focus(),
            onBlur: () => (open = false),
        }"
        :panel-attrs="{
            class: 'max-h-60 w-full overflow-y-auto p-1',
            role: 'listbox',
            'aria-label': label,
        }"
    >
        <template #trigger="{ open: expanded }">
            <span class="truncate">
                {{ options[selectedIndex]?.label ?? placeholder ?? label }}
            </span>
            <Icon
                :icon="expanded ? 'mdi:chevron-up' : 'mdi:chevron-down'"
                class="size-4 shrink-0 text-muted"
                aria-hidden="true"
            />
        </template>
        <div
            v-for="(option, index) in options"
            :id="`${id}-${index}`"
            :key="option.value"
            role="option"
            :aria-selected="index === selectedIndex"
            class="flex cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-sm hover:bg-button-hover"
            :class="{
                'bg-button forced-colors:outline': index === activeIndex,
            }"
            @mousedown.prevent
            @click="select(index)"
        >
            <span class="min-w-0 wrap-break-word">{{ option.label }}</span>
            <Icon
                v-if="index === selectedIndex"
                icon="mdi:check"
                class="size-4 shrink-0"
                aria-hidden="true"
            />
        </div>
    </Dropdown>
</template>
