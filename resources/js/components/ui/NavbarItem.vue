<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName } from './icons';

const props = defineProps<{
    icon?: IconName;
    iconTrailing?: IconName;
    href?: string;
    current?: boolean;
    external?: boolean;
    class?: string;
}>();

const emit = defineEmits<{ click: [event: MouseEvent] }>();
</script>

<template>
    <component
        :is="href ? (external ? 'a' : Link) : 'button'"
        :href="href"
        :type="href ? undefined : 'button'"
        :target="external ? '_blank' : undefined"
        :aria-current="current ? 'page' : undefined"
        :class="
            cn(
                'inline-flex h-8 shrink-0 pointer-coarse:h-10 items-center gap-2 rounded-lg px-3 text-sm font-medium whitespace-nowrap text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800 dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white',
                current && 'bg-zinc-800/5 text-zinc-800 dark:bg-white/10 dark:text-white',
                props.class,
            )
        "
        @click="emit('click', $event)"
    >
        <Icon v-if="icon" :name="icon" variant="mini" />
        <slot />
        <Icon v-if="iconTrailing" :name="iconTrailing" variant="micro" class="text-zinc-400" />
    </component>
</template>
