<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { cn } from '@/lib/cn';
import { areaPath, formatDateLike, linePath, niceMax, tickIndexes } from './chart';

const props = withDefaults(
    defineProps<{
        value: Array<Record<string, unknown>>;
        x: string;
        y: string;
        label?: string;
        curve?: 'smooth' | 'linear';
        area?: boolean;
        format?: Intl.DateTimeFormatOptions;
        tickFormat?: Intl.DateTimeFormatOptions;
        locale?: string;
        class?: string;
    }>(),
    {
        curve: 'smooth',
        area: true,
        format: () => ({ dateStyle: 'medium' }),
        tickFormat: () => ({ month: 'short', day: 'numeric' }),
        locale: 'en',
    },
);

const container = ref<HTMLElement | null>(null);
const width = ref(0);
const height = ref(0);
const hover = ref<number | null>(null);

let observer: ResizeObserver | null = null;

onMounted(() => {
    observer = new ResizeObserver(([entry]) => {
        width.value = entry?.contentRect.width ?? 0;
        height.value = entry?.contentRect.height ?? 0;
    });
    observer.observe(container.value!);
});

onBeforeUnmount(() => observer?.disconnect());

const padding = { top: 8, right: 8, bottom: 24, left: 40 };

const values = computed(() => props.value.map((row) => Number(row[props.y] ?? 0)));
const maxValue = computed(() => niceMax(Math.max(...values.value, 0)));
const plotWidth = computed(() => Math.max(width.value - padding.left - padding.right, 0));
const plotHeight = computed(() => Math.max(height.value - padding.top - padding.bottom, 0));
const baseline = computed(() => padding.top + plotHeight.value);

const points = computed(() =>
    values.value.map((value, index) => ({
        x:
            padding.left +
            (values.value.length > 1 ? (index / (values.value.length - 1)) * plotWidth.value : plotWidth.value / 2),
        y: padding.top + plotHeight.value - (value / maxValue.value) * plotHeight.value,
    })),
);

const line = computed(() => linePath(points.value, props.curve));
const fill = computed(() => areaPath(points.value, baseline.value, props.curve));

const yTicks = computed(() =>
    [0, 0.25, 0.5, 0.75, 1].map((fraction) => ({
        value: Math.round(maxValue.value * fraction),
        y: padding.top + plotHeight.value - fraction * plotHeight.value,
    })),
);

const xTicks = computed(() =>
    tickIndexes(points.value.length, Math.max(2, Math.min(7, Math.floor(plotWidth.value / 90)))).map((index) => ({
        x: points.value[index]!.x,
        label: formatDateLike(props.value[index]?.[props.x], props.locale, props.tickFormat),
    })),
);

const active = computed(() => (hover.value === null ? null : (props.value[hover.value] ?? null)));

function onMove(event: MouseEvent) {
    if (points.value.length === 0) {
        return;
    }

    const bounds = container.value!.getBoundingClientRect();
    const x = event.clientX - bounds.left;
    let nearest = 0;

    points.value.forEach((point, index) => {
        if (Math.abs(point.x - x) < Math.abs(points.value[nearest]!.x - x)) {
            nearest = index;
        }
    });

    hover.value = nearest;
}

const tooltipStyle = computed(() => {
    if (hover.value === null) {
        return {};
    }

    const point = points.value[hover.value]!;
    const flip = point.x > width.value / 2;

    return {
        left: `${flip ? point.x - 12 : point.x + 12}px`,
        top: `${Math.max(point.y - 12, padding.top)}px`,
        transform: flip ? 'translateX(-100%)' : undefined,
    };
});
</script>

<template>
    <div
        ref="container"
        :class="cn('relative w-full text-accent', props.class)"
        @mousemove="onMove"
        @mouseleave="hover = null"
    >
        <svg v-if="width && height" :width="width" :height="height" class="block overflow-visible">
            <g class="text-zinc-200 dark:text-white/10">
                <line
                    v-for="tick in yTicks"
                    :key="`grid-${tick.value}`"
                    :x1="padding.left"
                    :x2="width - padding.right"
                    :y1="tick.y"
                    :y2="tick.y"
                    stroke="currentColor"
                    stroke-dasharray="4 4"
                />
                <line
                    :x1="padding.left"
                    :x2="width - padding.right"
                    :y1="baseline"
                    :y2="baseline"
                    stroke="currentColor"
                />
            </g>
            <g class="fill-zinc-500 text-[11px] dark:fill-zinc-300">
                <text
                    v-for="tick in yTicks"
                    :key="`label-${tick.value}`"
                    :x="padding.left - 8"
                    :y="tick.y + 4"
                    text-anchor="end"
                >
                    {{ tick.value.toLocaleString(locale) }}
                </text>
                <text v-for="tick in xTicks" :key="`x-${tick.x}`" :x="tick.x" :y="height - 6" text-anchor="middle">
                    {{ tick.label }}
                </text>
            </g>
            <path v-if="area" :d="fill" fill="currentColor" fill-opacity="0.15" />
            <path :d="line" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" />
            <g v-if="hover !== null">
                <line
                    :x1="points[hover]!.x"
                    :x2="points[hover]!.x"
                    :y1="padding.top"
                    :y2="baseline"
                    stroke="currentColor"
                    class="text-zinc-300 dark:text-white/20"
                />
                <circle
                    :cx="points[hover]!.x"
                    :cy="points[hover]!.y"
                    r="4"
                    fill="currentColor"
                    class="stroke-white dark:stroke-zinc-800"
                    stroke-width="2"
                />
            </g>
        </svg>
        <div
            v-if="active"
            class="pointer-events-none absolute z-10 rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-xs shadow-sm dark:border-white/10 dark:bg-zinc-700"
            :style="tooltipStyle"
        >
            <div class="font-medium text-zinc-800 dark:text-white">{{ formatDateLike(active[x], locale, format) }}</div>
            <div class="mt-0.5 flex items-center gap-2 text-zinc-500 dark:text-zinc-300">
                <span class="size-2 rounded-full bg-current" />
                <span>{{ label ?? y }}</span>
                <span class="ml-auto font-medium text-zinc-800 tabular-nums dark:text-white">
                    {{ Number(active[y] ?? 0).toLocaleString(locale) }}
                </span>
            </div>
        </div>
    </div>
</template>
