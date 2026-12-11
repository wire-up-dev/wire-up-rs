<script setup lang="ts">
import { computed } from 'vue';
import { cn } from '@/lib/cn';

const props = withDefaults(
    defineProps<{
        src?: string | null;
        name?: string;
        initials?: string;
        size?: 'xs' | 'sm' | 'base' | 'lg' | 'xl';
        circle?: boolean;
        class?: string;
    }>(),
    { size: 'base' },
);

const sizes = {
    xs: 'size-6 text-xs',
    sm: 'size-8 text-sm',
    base: 'size-10 text-sm',
    lg: 'size-12 text-base',
    xl: 'size-16 text-base',
};

const radii = { xs: 'rounded-sm', sm: 'rounded-md', base: 'rounded-lg', lg: 'rounded-lg', xl: 'rounded-xl' };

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
                'relative isolate inline-flex shrink-0 items-center justify-center bg-zinc-200 font-medium text-zinc-800 select-none after:absolute after:inset-0 after:rounded-[inherit] after:inset-ring-1 after:inset-ring-black/7 dark:bg-zinc-600 dark:text-white dark:after:inset-ring-white/10',
                sizes[size],
                circle ? 'rounded-full' : radii[size],
                props.class,
            )
        "
        :title="name"
    >
        <img v-if="src" :src="src" :alt="name ?? ''" class="size-full rounded-[inherit] object-cover" />
        <template v-else>{{ letters }}</template>
    </span>
</template>
