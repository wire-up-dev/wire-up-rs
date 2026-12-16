<script setup lang="ts">
import { inject } from 'vue';
import { cn } from '@/lib/cn';

const props = defineProps<{ sticky?: boolean; class?: string }>();

const pinned = props.sticky || inject('tableScrolls', false);
</script>

<template>
    <thead
        :class="
            cn(
                'border-b border-zinc-800/10 dark:border-white/20',
                pinned &&
                    'sticky top-0 z-10 border-b-0 bg-white shadow-[inset_0_-1px_0_rgb(39_39_42/0.1)] dark:bg-zinc-800 dark:shadow-[inset_0_-1px_0_rgb(255_255_255/0.2)]',
                props.class,
            )
        "
    >
        <tr>
            <slot />
        </tr>
    </thead>
</template>
