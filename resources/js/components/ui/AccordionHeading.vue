<script setup lang="ts">
import { AccordionHeader, AccordionTrigger } from 'reka-ui';
import { inject } from 'vue';
import { cn } from '@/lib/cn';
import { accordionItemKey, accordionKey } from './accordion';
import Icon from './Icon.vue';

const props = withDefaults(defineProps<{ level?: 2 | 3 | 4; class?: string }>(), { level: 2 });

const group = inject(accordionKey, { transition: false, variant: 'default', register: () => {} });
const item = inject(accordionItemKey, null);
</script>

<template>
    <AccordionHeader :as="`h${level}`">
        <AccordionTrigger
            :class="
                cn(
                    'group/accordion-heading relative flex w-full touch-target-y items-center text-start text-sm font-medium',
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
                    variant="mini"
                    class="me-2 hidden text-zinc-800 group-data-[state=open]/accordion-heading:block dark:text-white"
                />
                <Icon
                    name="chevron-right"
                    variant="mini"
                    :class="
                        cn(
                            'me-2 block text-zinc-300 group-data-[state=open]/accordion-heading:hidden dark:text-zinc-400',
                            !item?.disabled.value &&
                                'group-hover/accordion-heading:text-zinc-800 dark:group-hover/accordion-heading:text-white',
                        )
                    "
                />
            </template>
            <template v-else>
                <Icon
                    name="chevron-up"
                    variant="mini"
                    class="ms-6 hidden text-zinc-800 group-data-[state=open]/accordion-heading:block dark:text-white"
                />
                <Icon
                    name="chevron-down"
                    variant="mini"
                    :class="
                        cn(
                            'ms-6 block text-zinc-300 group-data-[state=open]/accordion-heading:hidden dark:text-zinc-400',
                            !item?.disabled.value &&
                                'group-hover/accordion-heading:text-zinc-800 dark:group-hover/accordion-heading:text-white',
                        )
                    "
                />
            </template>
        </AccordionTrigger>
    </AccordionHeader>
</template>
