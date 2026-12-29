<script setup lang="ts">
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

export type BadgeColor =
    | 'zinc'
    | 'red'
    | 'orange'
    | 'amber'
    | 'yellow'
    | 'lime'
    | 'green'
    | 'emerald'
    | 'teal'
    | 'cyan'
    | 'sky'
    | 'blue'
    | 'indigo'
    | 'violet'
    | 'purple'
    | 'fuchsia'
    | 'pink'
    | 'rose';

const props = withDefaults(
    defineProps<{
        color?: BadgeColor;
        size?: 'base' | 'sm';
        variant?: 'default' | 'solid' | 'pill';
        icon?: IconName;
        as?: 'div' | 'button' | 'span';
        inset?: string;
        class?: string;
    }>(),
    { color: 'zinc', size: 'base', variant: 'default', as: 'div' },
);

const colors: Record<BadgeColor, string> = {
    zinc: 'text-zinc-700 bg-zinc-400/15 dark:text-zinc-300 dark:bg-white/10',
    red: 'text-red-700 bg-red-400/20 dark:text-red-200 dark:bg-red-400/40',
    orange: 'text-orange-700 bg-orange-400/20 dark:text-orange-200 dark:bg-orange-400/40',
    amber: 'text-amber-800 bg-amber-400/25 dark:text-amber-200 dark:bg-amber-400/40',
    yellow: 'text-yellow-800 bg-yellow-400/25 dark:text-yellow-200 dark:bg-yellow-400/40',
    lime: 'text-lime-800 bg-lime-400/25 dark:text-lime-200 dark:bg-lime-400/40',
    green: 'text-green-800 bg-green-400/20 dark:text-green-200 dark:bg-green-400/40',
    emerald: 'text-emerald-800 bg-emerald-400/20 dark:text-emerald-200 dark:bg-emerald-400/40',
    teal: 'text-teal-800 bg-teal-400/20 dark:text-teal-200 dark:bg-teal-400/40',
    cyan: 'text-cyan-800 bg-cyan-400/20 dark:text-cyan-200 dark:bg-cyan-400/40',
    sky: 'text-sky-800 bg-sky-400/20 dark:text-sky-200 dark:bg-sky-400/40',
    blue: 'text-blue-800 bg-blue-400/20 dark:text-blue-200 dark:bg-blue-400/40',
    indigo: 'text-indigo-700 bg-indigo-400/20 dark:text-indigo-200 dark:bg-indigo-400/40',
    violet: 'text-violet-700 bg-violet-400/20 dark:text-violet-200 dark:bg-violet-400/40',
    purple: 'text-purple-700 bg-purple-400/20 dark:text-purple-200 dark:bg-purple-400/40',
    fuchsia: 'text-fuchsia-700 bg-fuchsia-400/20 dark:text-fuchsia-200 dark:bg-fuchsia-400/40',
    pink: 'text-pink-700 bg-pink-400/20 dark:text-pink-200 dark:bg-pink-400/40',
    rose: 'text-rose-700 bg-rose-400/20 dark:text-rose-200 dark:bg-rose-400/40',
};

const insets: Record<string, string> = {
    top: '-mt-1',
    bottom: '-mb-1',
    left: '-ml-2',
    right: '-mr-2',
};
</script>

<template>
    <component
        :is="as"
        :type="as === 'button' ? 'button' : undefined"
        :class="
            cn(
                'inline-flex items-center gap-1 font-medium whitespace-nowrap',
                as === 'button' && 'relative touch-target',
                variant === 'pill' ? 'rounded-full' : 'rounded-md',
                size === 'sm' ? 'h-6 px-2 text-xs' : 'h-8 px-2.5 text-sm',
                colors[color],
                as === 'button' && 'cursor-pointer hover:opacity-80',
                inset && inset.split(' ').map((side) => insets[side]),
                props.class,
            )
        "
    >
        <Icon v-if="icon" :name="icon" variant="micro" />
        <slot />
    </component>
</template>
