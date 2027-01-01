<script setup lang="ts">
import ThemePicker from "@/components/ThemePicker.vue";
import ElevatedPanel from "@/components/basic/ElevatedPanel.vue";
import PageTitle from "@/components/basic/PageTitle.vue";
import { metadata } from "@/utils/metadata";
</script>

<template>
    <main id="main" class="grid min-h-screen md:grid-cols-2">
        <aside class="flex min-h-48 flex-col justify-between gap-8">
            <div class="grow">
                <div class="h-full flex justify-center items-center">
                    <PageTitle as="span" class="font-bold italic">
                        {{ metadata.name }}
                    </PageTitle>
                </div>
            </div>
            <div class="p-2">
                <ThemePicker />
            </div>
        </aside>
        <ElevatedPanel
            as="section"
            class="m-2 p-4 grid place-items-center shadow-xl"
        >
            <div class="grid w-full max-w-md gap-6">
                <slot />
            </div>
        </ElevatedPanel>
    </main>
</template>
