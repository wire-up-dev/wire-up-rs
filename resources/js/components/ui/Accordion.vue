<script setup lang="ts">
import { AccordionRoot } from 'reka-ui';
import { computed, provide } from 'vue';
import { cn } from '@/lib/cn';
import { accordionKey, type AccordionVariant } from './accordion';

const props = withDefaults(
    defineProps<{ exclusive?: boolean; transition?: boolean; variant?: AccordionVariant; class?: string }>(),
    { variant: 'default' },
);

const open = defineModel<string[]>({ default: () => [] });

provide(accordionKey, {
    transition: props.transition ?? false,
    variant: props.variant,
    register(value, expanded) {
        if (expanded && !open.value.includes(value)) {
            open.value = props.exclusive ? [value] : [...open.value, value];
        }
    },
});

const single = computed({
    get: () => open.value[0] ?? '',
    set: (value: string) => (open.value = value ? [value] : []),
});
</script>

<template>
    <AccordionRoot v-if="exclusive" v-model="single" type="single" collapsible :class="cn('block', props.class)">
        <slot />
    </AccordionRoot>
    <AccordionRoot v-else v-model="open" type="multiple" :class="cn('block', props.class)">
        <slot />
    </AccordionRoot>
</template>
