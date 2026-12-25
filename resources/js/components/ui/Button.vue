<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, useSlots } from 'vue';
import type { ClassValue } from 'clsx';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import Tooltip from './Tooltip.vue';
import type { IconName, IconVariant } from './icons';

defineOptions({ inheritAttrs: false });

export type ButtonVariant = 'outline' | 'primary' | 'filled' | 'ghost' | 'subtle' | 'danger';
export type ButtonSize = 'base' | 'sm' | 'xs';

const props = withDefaults(
    defineProps<{
        variant?: ButtonVariant;
        size?: ButtonSize;
        type?: 'button' | 'submit' | 'reset';
        icon?: IconName;
        iconTrailing?: IconName;
        iconVariant?: IconVariant;
        square?: boolean;
        inset?: boolean;
        loading?: boolean;
        held?: boolean;
        disabled?: boolean;
        href?: string;
        external?: boolean;
        tooltip?: string;
        tooltipPosition?: 'top' | 'bottom' | 'left' | 'right';
        class?: ClassValue;
    }>(),
    { variant: 'outline', size: 'base', type: 'button', iconVariant: undefined, square: undefined },
);

const variants: Record<ButtonVariant, string> = {
    outline:
        'bg-white hover:bg-zinc-50 dark:bg-zinc-700 dark:hover:bg-zinc-600/75 text-zinc-800 dark:text-white border border-zinc-200 border-b-zinc-300/80 dark:border-zinc-600 dark:hover:border-zinc-500 shadow-xs',
    primary: 'bg-accent hover:bg-accent/90 text-accent-foreground border border-black/10 dark:border-0 shadow-xs',
    filled: 'bg-zinc-800/5 hover:bg-zinc-800/10 dark:bg-white/10 dark:hover:bg-white/20 text-zinc-800 dark:text-white',
    ghost: 'bg-transparent hover:bg-zinc-800/5 dark:hover:bg-white/15 text-zinc-800 dark:text-white',
    subtle: 'bg-transparent hover:bg-zinc-800/5 dark:hover:bg-white/15 text-zinc-500 hover:text-zinc-800 dark:text-zinc-300 dark:hover:text-white',
    danger: 'bg-red-600 hover:bg-red-700 text-white border border-red-700 shadow-xs',
};

const sizes: Record<ButtonSize, { base: string; square: string; inset: string }> = {
    base: { base: 'h-10 px-4 text-sm', square: 'w-10 px-0', inset: '-my-2 -mx-4' },
    sm: { base: 'h-8 px-3 text-sm pointer-coarse:h-10', square: 'w-8 px-0 pointer-coarse:h-8', inset: '-my-1 -mx-3' },
    xs: { base: 'h-6 px-2 text-xs', square: 'w-6 px-0', inset: '-my-0.5 -mx-2' },
};

const slots = useSlots();

const waiting = computed(() => props.loading || props.held);

function refuse(event: Event) {
    if (waiting.value) {
        event.preventDefault();
        event.stopImmediatePropagation();
    }
}

const isSquare = computed(() => props.square ?? (!slots.default && !(props.icon && props.iconTrailing)));

const iconSize = computed<IconVariant>(
    () => props.iconVariant ?? (props.size !== 'xs' && isSquare.value ? 'mini' : 'micro'),
);

const iconClass = computed(() =>
    iconSize.value === 'outline' ? (isSquare.value && props.size !== 'xs' ? 'size-5' : 'size-4') : undefined,
);

const classes = computed(() =>
    cn(
        'relative inline-flex touch-target items-center justify-center gap-2 rounded-lg font-medium whitespace-nowrap select-none',
        'disabled:pointer-events-none disabled:opacity-75 aria-disabled:pointer-events-none aria-disabled:opacity-75',
        variants[props.variant],
        sizes[props.size].base,
        isSquare.value && sizes[props.size].square,
        props.inset && sizes[props.size].inset,
        props.class,
    ),
);

const tag = computed(() => (props.href ? (props.external ? 'a' : Link) : 'button'));
</script>

<template>
    <Tooltip v-if="tooltip" :content="tooltip" :position="tooltipPosition">
        <component
            :is="tag"
            :href="href"
            :type="href ? undefined : type"
            :disabled="disabled"
            :aria-disabled="waiting || undefined"
            @click.capture="refuse"
            :class="classes"
            :aria-label="isSquare && tooltip ? tooltip : undefined"
            :data-loading="loading || undefined"
            v-bind="$attrs"
        >
            <Icon v-if="loading" name="arrow-path" :variant="iconSize" :class="cn('animate-spin', iconClass)" />
            <Icon v-else-if="icon" :name="icon" :variant="iconSize" :class="iconClass" />
            <slot />
            <Icon v-if="iconTrailing" :name="iconTrailing" :variant="iconSize" :class="iconClass" />
        </component>
    </Tooltip>
    <component
        v-else
        :is="tag"
        :href="href"
        :type="href ? undefined : type"
        :disabled="disabled"
        :aria-disabled="waiting || undefined"
        @click.capture="refuse"
        :class="classes"
        :data-loading="loading || undefined"
        v-bind="$attrs"
    >
        <Icon v-if="loading" name="arrow-path" :variant="iconSize" :class="cn('animate-spin', iconClass)" />
        <Icon v-else-if="icon" :name="icon" :variant="iconSize" :class="iconClass" />
        <slot />
        <Icon v-if="iconTrailing" :name="iconTrailing" :variant="iconSize" :class="iconClass" />
    </component>
</template>
