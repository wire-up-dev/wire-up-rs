<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

export type CalloutVariant = 'secondary' | 'success' | 'warning' | 'danger';
export type CalloutColor = 'zinc' | 'blue' | 'green' | 'yellow' | 'orange' | 'red';

const props = withDefaults(
    defineProps<{
        variant?: CalloutVariant;
        color?: CalloutColor;
        heading?: string;
        text?: string;
        icon?: IconName;
        inline?: boolean;
        class?: string;
    }>(),
    { variant: 'secondary' },
);

const colors: Record<CalloutColor, string> = {
    zinc: '[--callout-border:var(--color-zinc-200)] dark:[--callout-border:color-mix(in_oklab,var(--color-white),transparent_95%)] [--callout-background:var(--color-zinc-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-zinc-400),transparent_90%)] [--callout-heading:var(--color-zinc-800)] dark:[--callout-heading:var(--color-zinc-200)] [--callout-text:var(--color-zinc-500)] dark:[--callout-text:var(--color-zinc-300)] [--callout-icon:var(--color-zinc-400)] dark:[--callout-icon:var(--color-zinc-400)]',
    blue: '[--callout-border:var(--color-blue-200)] dark:[--callout-border:color-mix(in_oklab,var(--color-blue-400),transparent_50%)] [--callout-background:var(--color-blue-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-blue-400),transparent_90%)] [--callout-heading:var(--color-blue-600)] dark:[--callout-heading:var(--color-blue-200)] [--callout-text:var(--color-blue-600)] dark:[--callout-text:var(--color-blue-300)] [--callout-icon:var(--color-blue-500)] dark:[--callout-icon:var(--color-blue-400)]',
    green: '[--callout-border:var(--color-green-300)] dark:[--callout-border:color-mix(in_oklab,var(--color-green-400),transparent_50%)] [--callout-background:var(--color-green-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-green-400),transparent_90%)] [--callout-heading:var(--color-green-600)] dark:[--callout-heading:var(--color-green-200)] [--callout-text:var(--color-green-600)] dark:[--callout-text:var(--color-green-300)] [--callout-icon:var(--color-green-500)] dark:[--callout-icon:var(--color-green-400)]',
    yellow: '[--callout-border:var(--color-yellow-400)] dark:[--callout-border:color-mix(in_oklab,var(--color-yellow-400),transparent_50%)] [--callout-background:var(--color-yellow-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-yellow-400),transparent_90%)] [--callout-heading:var(--color-yellow-600)] dark:[--callout-heading:var(--color-yellow-200)] [--callout-text:var(--color-yellow-700)] dark:[--callout-text:var(--color-yellow-300)] [--callout-icon:var(--color-yellow-500)] dark:[--callout-icon:var(--color-yellow-400)]',
    orange: '[--callout-border:var(--color-orange-200)] dark:[--callout-border:color-mix(in_oklab,var(--color-orange-400),transparent_50%)] [--callout-background:var(--color-orange-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-orange-400),transparent_90%)] [--callout-heading:var(--color-orange-600)] dark:[--callout-heading:var(--color-orange-200)] [--callout-text:var(--color-orange-600)] dark:[--callout-text:var(--color-orange-300)] [--callout-icon:var(--color-orange-500)] dark:[--callout-icon:var(--color-orange-400)]',
    red: '[--callout-border:var(--color-red-200)] dark:[--callout-border:color-mix(in_oklab,var(--color-red-400),transparent_50%)] [--callout-background:var(--color-red-50)] dark:[--callout-background:color-mix(in_oklab,var(--color-red-400),transparent_90%)] [--callout-heading:var(--color-red-700)] dark:[--callout-heading:var(--color-red-200)] [--callout-text:var(--color-red-700)] dark:[--callout-text:var(--color-red-300)] [--callout-icon:var(--color-red-400)] dark:[--callout-icon:var(--color-red-400)]',
};

const variantColors: Record<CalloutVariant, CalloutColor> = {
    secondary: 'zinc',
    success: 'green',
    warning: 'yellow',
    danger: 'red',
};

const fallbacks: Record<CalloutVariant, IconName> = {
    secondary: 'information-circle',
    success: 'check-circle',
    warning: 'exclamation-triangle',
    danger: 'exclamation-circle',
};

const iconName = computed(() => props.icon ?? fallbacks[props.variant]);
const palette = computed(() => colors[props.color ?? variantColors[props.variant]]);
</script>

<template>
    <div
        :class="
            cn(
                '@container flex rounded-xl border border-(--callout-border) bg-(--callout-background) p-2',
                palette,
                props.class,
            )
        "
        role="status"
        data-flux-callout
    >
        <div class="flex items-baseline py-2 ps-2 pe-0">
            <Icon :name="iconName" variant="mini" class="inline-block size-5 text-(--callout-icon)" />
        </div>

        <div
            :class="[
                'min-w-0 flex-1 ps-2',
                inline &&
                    '@md:flex @md:[&>[data-slot=content]:has([data-slot=heading]):has([data-slot=text])+[data-slot=actions]]:p-2',
            ]"
        >
            <div class="flex flex-1 flex-col justify-center gap-2 py-2 pe-3 @md:pe-4" data-slot="content">
                <div
                    v-if="heading || $slots.heading"
                    class="flex items-center gap-2 text-sm font-medium text-(--callout-heading)"
                    data-slot="heading"
                >
                    <slot name="heading">{{ heading }}</slot>
                </div>
                <div v-if="text || $slots.default" class="text-sm text-(--callout-text)" data-slot="text">
                    <slot>{{ text }}</slot>
                </div>
            </div>

            <div
                v-if="$slots.actions"
                :class="[
                    'flex items-center gap-2 self-start',
                    inline ? '@max-md:py-2 @md:m-[-2px] @md:flex-row-reverse @md:justify-end @md:ps-4' : 'py-2',
                ]"
                data-slot="actions"
            >
                <slot name="actions" />
            </div>
        </div>
    </div>
</template>
