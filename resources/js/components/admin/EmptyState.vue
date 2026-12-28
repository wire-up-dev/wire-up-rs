<script setup lang="ts">
import { Button, Heading, Icon, Link, Text } from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

defineProps<{ icon: IconName; heading: string; text?: string; filtered?: boolean; help?: string; level?: 1 | 2 }>();

defineEmits<{ clear: [] }>();

const traces = [
    'M10 40 H46',
    'M134 40 H170',
    'M90 10 V22',
    'M90 58 V70',
    'M24 16 H40 L52 28',
    'M156 64 H140 L128 52',
    'M24 64 H38 L50 52',
    'M156 16 H142 L130 28',
];
const vias: [number, number][] = [
    [10, 40],
    [170, 40],
    [90, 10],
    [90, 70],
    [24, 16],
    [156, 64],
    [24, 64],
    [156, 16],
];
</script>

<template>
    <div class="flex flex-col items-center px-6 py-14 text-center" data-empty-state>
        <svg viewBox="0 0 180 80" class="mb-5 h-20 w-44 text-zinc-300 dark:text-zinc-600" aria-hidden="true">
            <g fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                <path v-for="trace in traces" :key="trace" :d="trace" />
            </g>
            <g fill="currentColor">
                <circle v-for="[cx, cy] in vias" :key="`${cx}-${cy}`" :cx="cx" :cy="cy" r="2.5" />
            </g>
            <g class="text-brand" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round">
                <path
                    v-for="(trace, index) in traces.slice(0, 4)"
                    :key="`pulse-${trace}`"
                    :d="trace"
                    pathLength="100"
                    stroke-dasharray="18 82"
                    class="animate-circuit-pulse motion-reduce:hidden"
                    :style="{ animationDelay: `${index * 0.45}s` }"
                />
            </g>
            <rect
                x="46"
                y="22"
                width="88"
                height="36"
                rx="8"
                class="fill-white stroke-zinc-300 dark:fill-zinc-800 dark:stroke-zinc-600"
                stroke-width="1.5"
            />
        </svg>
        <div class="-mt-[4.75rem] mb-10 flex size-9 items-center justify-center text-brand">
            <Icon :name="icon" class="size-6" />
        </div>
        <Heading size="lg" :level="level">{{ heading }}</Heading>
        <Text v-if="text" variant="subtle" class="mt-1 max-w-sm">{{ text }}</Text>
        <Link v-if="help && !filtered" :href="`/admin/help?topic=${help}`" class="relative mt-3 touch-target-y text-sm"
            >How it works</Link
        >
        <Button v-if="filtered" class="mt-5" @click="$emit('clear')">Clear search and filters</Button>
        <div v-else-if="$slots.default" class="mt-5">
            <slot />
        </div>
    </div>
</template>
