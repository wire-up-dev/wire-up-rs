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
        :title="name"
        class="flex h-10 min-w-0 items-center gap-2 px-2 group-data-[collapsed]/sidebar:lg:w-10 group-data-[collapsed]/sidebar:lg:justify-center group-data-[collapsed]/sidebar:lg:px-0 group-data-[peek]/sidebar:lg:absolute group-data-[peek]/sidebar:lg:opacity-0 group-data-[collapsed]/sidebar:lg:group-has-[button:focus-visible]/sidebar-header:opacity-0"
    >
        <span v-if="logo" class="flex h-6 min-w-6 shrink-0 items-center justify-center overflow-hidden rounded-sm">
            <img :src="logo" :alt="name" :class="['h-6 min-w-6', logoDark && 'dark:hidden']" />
            <img v-if="logoDark" :src="logoDark" :alt="name" class="hidden h-6 min-w-6 dark:block" />
        </span>
        <span
            class="min-w-0 truncate text-sm font-medium text-zinc-800 group-data-[collapsed]/sidebar:lg:hidden dark:text-zinc-100"
        >
            {{ name }}
        </span>
    </component>
</template>
