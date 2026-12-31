<script setup lang="ts">
import { RadioGroupIndicator, RadioGroupItem } from 'reka-ui';
import { inject, useId } from 'vue';
import { cn } from '@/lib/cn';
import Description from './Description.vue';
import Icon from './Icon.vue';
import { radioSizeKey, radioVariantKey } from './radio';
import type { IconName } from './icons';

const props = defineProps<{
    value: string | number;
    label?: string;
    description?: string;
    icon?: IconName;
    disabled?: boolean;
    class?: string;
}>();

const variant = inject(radioVariantKey, 'default');
const size = inject(radioSizeKey, 'base');
const id = useId();
</script>

<template>
    <RadioGroupItem
        v-if="variant === 'segmented'"
        :value="value"
        :disabled="disabled"
        :class="
            cn(
                'relative flex flex-1 touch-target-y items-center justify-center gap-2 rounded-md text-sm font-medium whitespace-nowrap text-zinc-600 select-none dark:text-white/70',
                size === 'sm' ? 'px-3' : 'px-4',
                'hover:text-zinc-800 dark:hover:text-white',
                'data-[state=checked]:bg-white data-[state=checked]:text-zinc-800 data-[state=checked]:shadow-xs dark:data-[state=checked]:bg-white/20 dark:data-[state=checked]:text-white',
                'disabled:pointer-events-none disabled:cursor-default disabled:opacity-50 dark:disabled:opacity-75',
                props.class,
            )
        "
    >
        <Icon v-if="icon" :name="icon" :variant="size === 'sm' ? 'micro' : 'mini'" />
        <span v-if="label">{{ label }}</span>
        <slot />
    </RadioGroupItem>
    <div v-else :class="cn('flex items-start gap-3', props.class)">
        <RadioGroupItem
            :id="id"
            :value="value"
            :disabled="disabled"
            :class="
                cn(
                    'relative mt-px flex size-[1.125rem] touch-target shrink-0 items-center justify-center rounded-full border border-zinc-500/80 bg-white shadow-xs outline-offset-2 [print-color-adjust:exact] dark:border-white/45 dark:bg-white/10',
                    'data-[state=checked]:border-transparent data-[state=checked]:bg-accent data-[state=checked]:shadow-none',
                    'disabled:border-zinc-200 disabled:opacity-75 disabled:shadow-none data-[state=checked]:disabled:opacity-50 dark:disabled:border-white/5',
                )
            "
        >
            <RadioGroupIndicator class="block size-2 rounded-full bg-accent-foreground" />
        </RadioGroupItem>
        <div v-if="label || description" class="grid gap-1.5">
            <label
                v-if="label"
                :for="id"
                :class="
                    cn(
                        'inline-flex items-center text-sm font-medium text-zinc-800 select-none dark:text-white',
                        disabled && 'opacity-50',
                    )
                "
                >{{ label }}</label
            >
            <Description v-if="description">{{ description }}</Description>
        </div>
    </div>
</template>
