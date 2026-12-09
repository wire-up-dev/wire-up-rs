<script setup lang="ts">
import { computed } from 'vue';
import { Radio, RadioGroup } from '@/components/ui';

const props = withDefaults(
    defineProps<{
        target: { columns: number | string };
        choices: number[];
        labels?: Record<number, string>;
        label?: string;
    }>(),
    { labels: () => ({}), label: 'Columns' },
);

const columns = computed({
    get: () => Number(props.target.columns),
    set: (value) => {
        props.target.columns = Number(value);
    },
});
</script>

<template>
    <RadioGroup v-model="columns" variant="segmented" :label="label">
        <Radio v-for="choice in choices" :key="choice" :value="choice" :label="labels[choice] ?? String(choice)" />
    </RadioGroup>
</template>
