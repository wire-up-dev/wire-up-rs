<script setup lang="ts">
import { computed, ref, useId } from 'vue';
import { cn } from '@/lib/cn';
import { showDay } from '@/lib/time';

const props = defineProps<{
    points: { date: string; value: number }[];
    label: string;
    class?: string;
}>();

const top = 15;
const base = 90;
const gradient = `spark-${useId()}`;
const hovered = ref<number | null>(null);

const coordinates = computed(() => {
    const max = Math.max(1, ...props.points.map((point) => point.value));
    const last = Math.max(1, props.points.length - 1);

    return props.points.map((point, index) => ({
        x: (index / last) * 100,
        y: base - (point.value / max) * (base - top),
    }));
});

const line = computed(() =>
    coordinates.value.map((point, index) => `${index ? 'L' : 'M'}${point.x},${point.y}`).join(' '),
);
const area = computed(() => (coordinates.value.length ? `${line.value} L100,100 L0,100 Z` : ''));

const active = computed(() => hovered.value ?? coordinates.value.length - 1);
const dot = computed(() => coordinates.value[active.value]);
const tip = computed(() => {
    const point = props.points[active.value];
    if (!point) {
        return '';
    }
    const day = showDay(new Date(`${point.date}T00:00:00`), { year: undefined });

    return `${props.label} · ${day}: ${new Intl.NumberFormat('en-US').format(point.value)}`;
});

function track(event: PointerEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
    hovered.value = Math.round(ratio * (props.points.length - 1));
}
</script>

<template>
    <div
        v-if="points.length > 1"
        :class="cn('group/spark relative', props.class)"
        role="img"
        :aria-label="`${label}, last ${points.length} days`"
        @pointermove="track"
        @pointerleave="hovered = null"
    >
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="absolute inset-0 size-full overflow-visible">
            <defs>
                <linearGradient :id="gradient" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0" stop-color="currentColor" stop-opacity="0.22" />
                    <stop offset="1" stop-color="currentColor" stop-opacity="0" />
                </linearGradient>
            </defs>
            <path :d="area" :fill="`url(#${gradient})`" />
            <path
                :d="line"
                fill="none"
                stroke="currentColor"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
                vector-effect="non-scaling-stroke"
            />
        </svg>
        <span
            v-if="dot"
            class="absolute size-1.5 -translate-1/2 rounded-full bg-current transition-all duration-150"
            :style="{ left: `${dot.x}%`, top: `${dot.y}%` }"
        />
        <span
            class="pointer-events-none absolute right-2 -top-7 rounded-md bg-zinc-800 px-1.5 py-0.5 text-xs whitespace-nowrap text-white opacity-0 transition-opacity group-hover/spark:opacity-100 dark:bg-white dark:text-zinc-800"
        >
            {{ tip }}
        </span>
    </div>
</template>
