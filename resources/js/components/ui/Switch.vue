<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from 'reka-ui';
import { useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';

const props = withDefaults(
    defineProps<{
        label?: string;
        description?: string;
        align?: 'left' | 'right';
        disabled?: boolean;
        class?: string;
    }>(),
    { align: 'right' },
);

const model = defineModel<boolean>({ default: false });

const id = useId();
</script>

<template>
    <div :class="cn('flex items-start gap-3', align === 'right' && 'justify-between', props.class)">
        <div v-if="(label || description) && align === 'right'" class="grid gap-1">
            <label
                v-if="label"
                :for="id"
                class="text-sm leading-5 font-medium text-zinc-800 select-none dark:text-white"
                >{{ label }}</label
            >
            <Description v-if="description">{{ description }}</Description>
        </div>
        <SwitchRoot
            :id="id"
            v-model="model"
            :disabled="disabled"
            :class="
                cn(
                    'relative inline-flex h-5 w-8 shrink-0 items-center rounded-full border border-transparent bg-zinc-300 transition dark:bg-white/20',
                    'data-[state=checked]:bg-accent',
                    'focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-accent-foreground focus:outline-hidden disabled:opacity-75',
                )
            "
        >
            <SwitchThumb
                class="block size-4 translate-x-0.5 rounded-full bg-white shadow-sm transition data-[state=checked]:translate-x-3.5 dark:data-[state=checked]:bg-zinc-800"
            />
        </SwitchRoot>
        <div v-if="(label || description) && align === 'left'" class="grid gap-1">
            <label
                v-if="label"
                :for="id"
                class="text-sm leading-5 font-medium text-zinc-800 select-none dark:text-white"
                >{{ label }}</label
            >
            <Description v-if="description">{{ description }}</Description>
        </div>
    </div>
</template>
