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
                'inline-flex shrink-0 items-center justify-center gap-2 rounded-md px-3 font-medium whitespace-nowrap text-zinc-500 transition select-none dark:text-zinc-400',
                size === 'sm' ? 'h-6 text-xs' : 'h-8 text-sm',
                'hover:text-zinc-800 dark:hover:text-white',
                'data-[state=checked]:bg-white data-[state=checked]:text-zinc-800 data-[state=checked]:shadow-xs dark:data-[state=checked]:bg-zinc-700 dark:data-[state=checked]:text-white',
                'focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-accent-foreground focus:outline-hidden disabled:opacity-75',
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
                    'mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full border border-zinc-300 bg-white shadow-xs dark:border-white/10 dark:bg-white/10',
                    'data-[state=checked]:border-accent data-[state=checked]:bg-accent',
                    'focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-accent-foreground focus:outline-hidden disabled:opacity-75',
                )
            "
        >
            <RadioGroupIndicator class="block size-2 rounded-full bg-accent-foreground" />
        </RadioGroupItem>
        <div v-if="label || description" class="grid gap-1">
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
