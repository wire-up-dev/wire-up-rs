<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = withDefaults(defineProps<{ value: string | number; duration?: number }>(), { duration: 700 });

type Parts = { prefix: string; number: number; decimals: number; grouped: boolean; suffix: string };

const shown = ref(String(props.value));
let frame = 0;
let current = 0;

function parse(value: string | number): Parts | null {
    const text = typeof value === 'number' ? new Intl.NumberFormat('en-US').format(value) : value;
    const match = /-?\d[\d,]*(?:\.(\d+))?/.exec(text);
    if (!match) {
        return null;
    }

    const parts = {
        prefix: text.slice(0, match.index),
        number: Number(match[0].replaceAll(',', '')),
        decimals: match[1]?.length ?? 0,
        grouped: match[0].includes(','),
        suffix: text.slice(match.index + match[0].length),
    };

    return render(parts, parts.number) === text ? parts : null;
}

function render(parts: Parts, value: number): string {
    const number = new Intl.NumberFormat('en-US', {
        minimumFractionDigits: parts.decimals,
        maximumFractionDigits: parts.decimals,
        useGrouping: parts.grouped || Math.abs(value) >= 1000 ? 'always' : false,
    }).format(value);

    return `${parts.prefix}${number}${parts.suffix}`;
}

function animate(value: string | number) {
    cancelAnimationFrame(frame);

    const parts = parse(value);
    const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (!parts || reduced || parts.number === current) {
        shown.value = typeof value === 'number' ? new Intl.NumberFormat('en-US').format(value) : value;
        current = parts?.number ?? current;
        return;
    }

    const from = current;
    const started = performance.now();

    const step = (now: number) => {
        const progress = Math.min(1, (now - started) / props.duration);
        const eased = 1 - (1 - progress) ** 3;
        current = from + (parts.number - from) * eased;
        shown.value = progress < 1 ? render(parts, current) : String(value);
        if (progress < 1) {
            frame = requestAnimationFrame(step);
        } else {
            current = parts.number;
            shown.value = typeof value === 'number' ? new Intl.NumberFormat('en-US').format(value) : value;
        }
    };

    frame = requestAnimationFrame(step);
}

onMounted(() => animate(props.value));
watch(
    () => props.value,
    (value) => animate(value),
);
onBeforeUnmount(() => cancelAnimationFrame(frame));
</script>

<template>
    <span class="tabular-nums">{{ shown }}</span>
</template>
