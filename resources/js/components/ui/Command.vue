<script setup lang="ts">
import { ListboxRoot } from 'reka-ui';
import { useTemplateRef } from 'vue';
import { cn } from '@/lib/cn';

const props = defineProps<{ class?: string }>();

const emit = defineEmits<{ select: [value: string] }>();

const list = useTemplateRef<{ highlightFirstItem: () => void }>('list');

defineExpose({ highlightFirst: () => list.value?.highlightFirstItem() });

function onSelect(value: unknown) {
    if (typeof value === 'string' && value !== '') {
        emit('select', value);
    }
}
</script>

<template>
    <ListboxRoot
        ref="list"
        :model-value="null"
        selection-behavior="replace"
        highlight-on-hover
        :class="
            cn(
                'flex flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xl dark:border-white/10 dark:bg-zinc-800',
                props.class,
            )
        "
        @update:model-value="onSelect"
    >
        <slot />
    </ListboxRoot>
</template>
