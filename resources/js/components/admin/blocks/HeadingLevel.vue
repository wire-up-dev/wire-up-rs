<script setup lang="ts">
import { computed } from 'vue';
import { Select, SelectOption } from '@/components/ui';

const props = defineProps<{ target: Record<string, unknown> }>();

const level = computed({
    get: () => (typeof props.target.headingLevel === 'string' ? props.target.headingLevel : ''),
    set: (value) => {
        props.target.headingLevel = value ?? '';
    },
});
</script>

<template>
    <Select
        v-model="level"
        label="Heading level"
        description="Where this heading sits in the page outline. The size does not change."
    >
        <SelectOption value="" label="Automatic" />
        <SelectOption
            v-for="option in ['h1', 'h2', 'h3', 'h4']"
            :key="option"
            :value="option"
            :label="option.toUpperCase()"
        />
    </Select>
</template>
