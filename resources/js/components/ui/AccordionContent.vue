<script setup lang="ts">
import { AccordionContent } from 'reka-ui';
import { inject } from 'vue';
import { cn } from '@/lib/cn';
import { accordionKey } from './accordion';

const props = defineProps<{ class?: string }>();

const group = inject(accordionKey, { transition: false, variant: 'default', register: () => {} });
</script>

<template>
    <AccordionContent
        :class="
            cn(
                group.transition
                    ? 'overflow-hidden data-[state=closed]:animate-accordion-up data-[state=open]:animate-accordion-down'
                    : 'data-[state=closed]:overflow-hidden',
            )
        "
    >
        <div :class="cn('pt-2 text-sm text-zinc-500 dark:text-zinc-300', props.class)">
            <slot />
        </div>
    </AccordionContent>
</template>
