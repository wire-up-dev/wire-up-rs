<script setup lang="ts">
import { Link as InertiaLink } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Card, CountUp, Heading, Icon, Sparkline, Subheading } from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

const props = defineProps<{
    icon: IconName;
    value: number | string;
    label: string;
    points: { date: string; value: number }[];
    trend: string;
    tone: 'sky' | 'amber' | 'violet' | 'emerald';
    href?: string;
    clickable?: boolean;
}>();

defineEmits<{ click: [] }>();

const tones = {
    sky: { icon: 'bg-sky-500/10 text-sky-600 dark:text-sky-400', line: 'text-sky-500 dark:text-sky-400' },
    amber: { icon: 'bg-amber-500/10 text-amber-600 dark:text-amber-400', line: 'text-amber-500 dark:text-amber-400' },
    violet: {
        icon: 'bg-violet-500/10 text-violet-600 dark:text-violet-400',
        line: 'text-violet-500 dark:text-violet-400',
    },
    emerald: {
        icon: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
        line: 'text-emerald-500 dark:text-emerald-400',
    },
};

const root = computed(() => (props.href ? InertiaLink : props.clickable ? 'button' : 'div'));
const linked = computed(() => Boolean(props.href) || props.clickable);
</script>

<template>
    <component
        :is="root"
        :href="href"
        :type="root === 'button' ? 'button' : undefined"
        :class="['block rounded-xl text-start max-xl:last:odd:col-span-2', linked && 'cursor-pointer']"
        v-bind="href ? { prefetch: true } : {}"
        @click="clickable && $emit('click')"
    >
        <Card
            :class="[
                'relative flex h-full flex-col gap-2 overflow-hidden p-4 pb-10 sm:flex-row sm:items-center sm:gap-4 sm:p-6 sm:pb-11',
                linked && 'transition hover:shadow-md',
            ]"
        >
            <div
                :class="[
                    'relative flex size-9 shrink-0 items-center justify-center rounded-xl sm:size-12',
                    tones[tone].icon,
                ]"
            >
                <Icon :name="icon" class="size-5 sm:size-6" />
                <slot name="icon" />
            </div>
            <div class="min-w-0">
                <Heading size="xl" as="div"><CountUp :value="value" /></Heading>
                <Subheading>{{ label }}</Subheading>
            </div>
            <Sparkline
                :points="points"
                :label="trend"
                :class="`absolute inset-x-0 bottom-0 h-10 ${tones[tone].line}`"
            />
        </Card>
    </component>
</template>
