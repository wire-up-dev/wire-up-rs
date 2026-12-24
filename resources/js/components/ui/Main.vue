<script setup lang="ts">
import { cn } from '@/lib/cn';

const props = defineProps<{ container?: boolean; class?: string }>();
</script>

<template>
    <main
        id="main"
        tabindex="-1"
        data-admin-main
        :class="
            cn('min-w-0 flex-1 p-4 focus:outline-hidden lg:p-8', container && 'mx-auto w-full max-w-6xl', props.class)
        "
    >
        <slot />
    </main>
</template>
