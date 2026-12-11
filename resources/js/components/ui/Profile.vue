<script setup lang="ts">
import { cn } from '@/lib/cn';
import Avatar from './Avatar.vue';
import Icon from './Icon.vue';

const props = withDefaults(
    defineProps<{
        name?: string;
        avatar?: string | null;
        initials?: string;
        size?: 'base' | 'sm';
        chevron?: boolean;
        class?: string;
    }>(),
    { size: 'base', chevron: true },
);
</script>

<template>
    <button
        type="button"
        :class="
            cn(
                'group flex items-center rounded-lg p-1 hover:bg-zinc-800/5 focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-hidden dark:hover:bg-white/15',
                props.class,
            )
        "
    >
        <Avatar :src="avatar" :name="name" :initials="initials" size="sm" />
        <span
            v-if="name"
            class="mx-2 hidden truncate text-sm font-medium text-zinc-500 group-hover:text-zinc-800 sm:inline dark:text-white/80 dark:group-hover:text-white"
            >{{ name }}</span
        >
        <span v-if="chevron" class="ms-auto flex size-8 shrink-0 items-center justify-center">
            <Icon
                name="chevron-down"
                variant="micro"
                class="text-zinc-400 group-hover:text-zinc-800 dark:text-white/80 dark:group-hover:text-white"
            />
        </span>
    </button>
</template>
