<script setup lang="ts" generic="Value extends string | boolean">
import { Icon } from "@iconify/vue";
import { computed, useId } from "vue";

const props = defineProps<{
    label: string;
    tabs: readonly { value: Value; label: string; icon?: string }[];
    mode?: "tabs" | "selection";
    raised?: boolean;
}>();
const value = defineModel<Value>({ required: true });
const id = useId();
const isSelection = computed(() => props.mode === "selection");
const activeIndex = computed(() =>
    Math.max(
        0,
        props.tabs.findIndex((tab) => tab.value === value.value),
    ),
);

function onKeyDown(event: KeyboardEvent, index: number) {
    const count = props.tabs.length;
    let nextIndex: number;
    switch (event.key) {
        case "ArrowUp":
        case "ArrowLeft":
            if (event.key === "ArrowUp" && !isSelection.value) {
                return;
            }
            nextIndex = (index + count - 1) % count;
            break;
        case "ArrowDown":
        case "ArrowRight":
            if (event.key === "ArrowDown" && !isSelection.value) {
                return;
            }
            nextIndex = (index + 1) % count;
            break;
        case "Home":
            nextIndex = 0;
            break;
        case "End":
            nextIndex = count - 1;
            break;
        default:
            return;
    }
    const nextTab = props.tabs[nextIndex];
    if (!nextTab) {
        return;
    }
    event.preventDefault();
    value.value = nextTab.value;
    document.getElementById(`${id}-tab-${nextIndex}`)?.focus();
}
</script>

<template>
    <div>
        <div
            class="inline-flex max-w-full flex-wrap gap-1 rounded-lg p-1 inset-shadow-sm forced-colors:border"
            :class="raised ? 'bg-surface-1' : 'bg-field'"
            :role="isSelection ? 'radiogroup' : 'tablist'"
            :aria-label="label"
        >
            <button
                v-for="(tab, index) in tabs"
                :id="`${id}-tab-${index}`"
                :key="String(tab.value)"
                type="button"
                :role="isSelection ? 'radio' : 'tab'"
                :class="[
                    'rounded-md text-sm transition-[background-color,color,box-shadow] duration-200 motion-reduce:transition-none',
                    tab.icon ? 'grid size-8 place-items-center' : 'px-3 py-1.5',
                    index === activeIndex
                        ? 'bg-accent-surface text-accent forced-colors:outline'
                        : [
                              'text-muted hover:text-content',
                              raised
                                  ? 'hover:bg-surface-2'
                                  : 'hover:bg-surface-1',
                          ],
                ]"
                :title="tab.icon ? tab.label : undefined"
                :aria-label="tab.icon ? tab.label : undefined"
                :aria-controls="
                    isSelection ? undefined : `${id}-panel-${index}`
                "
                :aria-selected="isSelection ? undefined : index === activeIndex"
                :aria-checked="isSelection ? index === activeIndex : undefined"
                :tabindex="index === activeIndex ? 0 : -1"
                @click="value = tab.value"
                @keydown="onKeyDown($event, index)"
            >
                <Icon
                    v-if="tab.icon"
                    :icon="tab.icon"
                    class="size-4"
                    aria-hidden="true"
                />
                <template v-else>{{ tab.label }}</template>
            </button>
        </div>
        <template v-if="!isSelection">
            <div
                v-for="(tab, index) in tabs"
                v-show="index === activeIndex"
                :id="`${id}-panel-${index}`"
                :key="String(tab.value)"
                role="tabpanel"
                :aria-labelledby="`${id}-tab-${index}`"
                tabindex="0"
            >
                <slot :name="String(tab.value)" />
            </div>
        </template>
    </div>
</template>
