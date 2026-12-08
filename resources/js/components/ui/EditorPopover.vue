<script setup lang="ts">
import { PopoverContent, PopoverPortal, PopoverRoot, PopoverTrigger } from 'reka-ui';
import { cn } from '@/lib/cn';
import EditorButton from './EditorButton.vue';
import type { IconName } from './icons';

const props = defineProps<{ icon: IconName; label: string; active?: boolean; class?: string }>();

const emit = defineEmits<{ open: [] }>();

const open = defineModel<boolean>('open', { default: false });

function onOpen(value: boolean) {
    open.value = value;

    if (value) {
        emit('open');
    }
}
</script>

<template>
    <PopoverRoot :open="open" @update:open="onOpen">
        <PopoverTrigger as-child>
            <EditorButton :icon="icon" :label="label" :active="active" />
        </PopoverTrigger>
        <PopoverPortal>
            <PopoverContent
                :side-offset="6"
                align="center"
                :class="
                    cn(
                        'z-50 w-64 rounded-lg border border-zinc-200 bg-white p-4 shadow-lg dark:border-white/10 dark:bg-zinc-700',
                        props.class,
                    )
                "
            >
                <slot :close="() => onOpen(false)" />
            </PopoverContent>
        </PopoverPortal>
    </PopoverRoot>
</template>
