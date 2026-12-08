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
                'inline-flex items-center gap-2 rounded-lg p-1 text-sm font-medium text-zinc-800 hover:bg-zinc-800/5 focus-visible:ring-2 focus-visible:ring-accent focus-visible:outline-hidden dark:text-white dark:hover:bg-white/10',
                name && 'pr-2',
                props.class,
            )
        "
    >
        <Avatar :src="avatar" :name="name" :initials="initials" :size="size === 'sm' ? 'sm' : 'base'" />
        <span v-if="name" class="hidden truncate sm:inline">{{ name }}</span>
        <Icon v-if="chevron" name="chevron-down" variant="micro" class="text-zinc-400" />
    </button>
</template>
