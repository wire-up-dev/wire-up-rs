<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        src?: string | null;
        name?: string;
        initials?: string;
        size?: 'xs' | 'sm' | 'base' | 'lg' | 'xl';
        class?: string;
    }>(),
    { size: 'base' },
);

const sizes = {
    xs: 'size-6 text-[10px]',
    sm: 'size-8 text-xs',
    base: 'size-10 text-sm',
    lg: 'size-12 text-base',
    xl: 'size-16 text-xl',
};

const letters = computed(() => {
    if (props.initials) {
        return props.initials;
    }

    return (props.name ?? '')
        .split(' ')
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part.charAt(0).toUpperCase())
        .join('');
});
</script>

<template>
    <span
        :class="
            cn(
                'inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-zinc-800/10 font-medium text-zinc-600 select-none dark:bg-white/15 dark:text-zinc-200',
                sizes[size],
                props.class,
            )
        "
        :title="name"
    >
        <img v-if="src" :src="src" :alt="name ?? ''" class="size-full object-cover" />
        <template v-else>{{ letters }}</template>
    </span>
</template>
