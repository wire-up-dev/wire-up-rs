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
                    'group relative inline-flex h-5 w-8 touch-target min-w-8 shrink-0 items-center rounded-full bg-zinc-800/15 transition outline-offset-2 [print-color-adjust:exact] dark:border dark:border-white/20 dark:bg-transparent',
                    'data-[state=checked]:border-0 data-[state=checked]:bg-accent',
                    'disabled:opacity-50 dark:disabled:border-white/10',
                )
            "
        >
            <SwitchThumb
                class="block size-3.5 translate-x-[0.1875rem] rounded-full bg-white transition data-[state=checked]:translate-x-[0.9375rem] data-[state=checked]:bg-accent-foreground rtl:-translate-x-[0.1875rem] dark:translate-x-[0.125rem] dark:data-[state=checked]:translate-x-[0.9375rem] rtl:data-[state=checked]:-translate-x-[0.9375rem] dark:rtl:-translate-x-[0.125rem] dark:rtl:data-[state=checked]:-translate-x-[0.9375rem]"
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
