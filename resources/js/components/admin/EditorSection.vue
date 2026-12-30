<script setup lang="ts">
import { ref, useId, watch } from 'vue';
import { Description, Heading, Icon } from '@/components/ui';

const props = defineProps<{
    heading: string;
    description?: string;
    fields: string[];
    errors: Partial<Record<string, string>>;
}>();

const id = useId();
const open = ref(false);

defineExpose({ show: () => (open.value = true) });

watch(
    () => props.errors,
    (errors) => {
        if (Object.keys(errors).some((key) => props.fields.some((field) => key.startsWith(field)))) {
            open.value = true;
        }
    },
    { immediate: true },
);
</script>

<template>
    <fieldset class="grid min-w-0 gap-2 pb-6">
        <Heading :level="2">
            <button
                type="button"
                class="group relative flex w-full touch-target-y items-center justify-between gap-3 rounded-md text-left"
                :aria-expanded="open"
                :aria-controls="id"
                @click="open = !open"
            >
                {{ heading }}
                <Icon
                    :name="open ? 'chevron-up' : 'chevron-down'"
                    variant="mini"
                    class="shrink-0 text-zinc-400 group-hover:text-zinc-800 dark:group-hover:text-white"
                />
            </button>
        </Heading>
        <Description v-if="description">{{ description }}</Description>

        <div v-show="open" :id="id" class="mt-4 flex flex-col gap-6">
            <slot />
        </div>
    </fieldset>
</template>
