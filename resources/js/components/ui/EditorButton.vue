<script setup lang="ts">
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';
import Tooltip from './Tooltip.vue';

const props = defineProps<{
    icon: IconName;
    label: string;
    active?: boolean;
    disabled?: boolean;
    class?: string;
}>();

const emit = defineEmits<{ click: [] }>();
</script>

<template>
    <Tooltip :content="label">
        <button
            type="button"
            :aria-label="label"
            :data-active="active ? '' : undefined"
            :disabled="disabled"
            :class="
                cn(
                    'relative inline-flex size-8 shrink-0 touch-target-y items-center justify-center rounded-md text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 disabled:opacity-40 disabled:hover:bg-transparent data-[active]:bg-zinc-800/10 data-[active]:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white dark:data-[active]:bg-white/15 dark:data-[active]:text-white',
                    props.class,
                )
            "
            @mousedown.prevent
            @click="emit('click')"
        >
            <Icon :name="icon" variant="mini" />
        </button>
    </Tooltip>
</template>
