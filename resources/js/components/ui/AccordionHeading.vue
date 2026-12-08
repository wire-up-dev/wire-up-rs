<script setup lang="ts">
import { AccordionHeader, AccordionTrigger } from 'reka-ui';
import { inject } from 'vue';
import { cn } from '@/lib/cn';
import { accordionItemKey, accordionKey } from './accordion';
import Icon from './Icon.vue';

const props = defineProps<{ class?: string }>();

const group = inject(accordionKey, { transition: false, variant: 'default', register: () => {} });
const item = inject(accordionItemKey, null);
</script>

<template>
    <AccordionHeader as="div">
        <AccordionTrigger
            :class="
                cn(
                    'group/accordion-heading flex w-full items-center text-start text-sm font-medium',
                    group.variant === 'reverse' ? 'flex-row-reverse justify-end' : 'justify-between',
                    item?.disabled.value
                        ? 'cursor-default text-zinc-400'
                        : 'cursor-pointer text-zinc-800 dark:text-white',
                    props.class,
                )
            "
        >
            <span class="flex-1"><slot /></span>
            <template v-if="group.variant === 'reverse'">
                <Icon
                    name="chevron-down"
                    variant="micro"
                    class="me-2 hidden text-zinc-800 group-data-[state=open]/accordion-heading:block dark:text-white"
                />
                <Icon
                    name="chevron-right"
                    variant="micro"
                    class="me-2 block text-zinc-400 group-data-[state=open]/accordion-heading:hidden"
                />
            </template>
            <template v-else>
                <Icon
                    name="chevron-up"
                    variant="micro"
                    class="ms-6 hidden text-zinc-800 group-data-[state=open]/accordion-heading:block dark:text-white"
                />
                <Icon
                    name="chevron-down"
                    variant="micro"
                    class="ms-6 block text-zinc-400 group-data-[state=open]/accordion-heading:hidden"
                />
            </template>
        </AccordionTrigger>
    </AccordionHeader>
</template>
