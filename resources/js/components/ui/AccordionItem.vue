<script setup lang="ts">
import { AccordionItem } from 'reka-ui';
import { inject, provide, toRef, useId } from 'vue';
import { cn } from '@/lib/cn';
import { accordionItemKey, accordionKey } from './accordion';
import AccordionContent from './AccordionContent.vue';
import AccordionHeading from './AccordionHeading.vue';

const props = defineProps<{ expanded?: boolean; disabled?: boolean; heading?: string; class?: string }>();

const value = useId();

inject(accordionKey)?.register(value, props.expanded ?? false);

provide(accordionItemKey, { disabled: toRef(() => props.disabled ?? false) });
</script>

<template>
    <AccordionItem
        :value="value"
        :disabled="disabled"
        :class="
            cn(
                'block border-b border-zinc-800/10 pt-4 pb-4 first:pt-0 last:border-b-0 last:pb-0 dark:border-white/10',
                props.class,
            )
        "
    >
        <template v-if="heading">
            <AccordionHeading>{{ heading }}</AccordionHeading>
            <AccordionContent><slot /></AccordionContent>
        </template>
        <slot v-else />
    </AccordionItem>
</template>
