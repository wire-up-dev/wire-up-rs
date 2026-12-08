<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

defineProps<{
    name: string;
    href?: string;
    logo?: string;
    logoDark?: string;
    external?: boolean;
}>();
</script>

<template>
    <component
        :is="href ? (external ? 'a' : Link) : 'div'"
        :href="href"
        :target="external ? '_blank' : undefined"
        class="flex min-w-0 items-center gap-2.5 rounded-lg px-2 py-1 text-zinc-800 dark:text-white"
    >
        <template v-if="logo">
            <img :src="logo" :alt="name" :class="['size-7 shrink-0', logoDark && 'dark:hidden']" />
            <img v-if="logoDark" :src="logoDark" :alt="name" class="hidden size-7 shrink-0 dark:block" />
        </template>
        <span class="truncate text-sm font-semibold group-data-[collapsed]/sidebar:lg:hidden">{{ name }}</span>
    </component>
</template>
