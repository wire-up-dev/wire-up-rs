<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { DropdownMenuItem } from 'reka-ui';
import { cn } from '@/lib/cn';
import Icon from './Icon.vue';
import type { IconName, IconVariant } from './icons';
import { menuItemClasses } from './menu';

const props = withDefaults(
    defineProps<{
        icon?: IconName;
        iconVariant?: IconVariant;
        variant?: 'default' | 'danger';
        href?: string;
        external?: boolean;
        disabled?: boolean;
        class?: string;
    }>(),
    { variant: 'default', iconVariant: 'mini' },
);

const emit = defineEmits<{ select: [] }>();
</script>

<template>
    <DropdownMenuItem
        :as-child="Boolean(href)"
        :disabled="disabled"
        :class="
            cn(
                menuItemClasses,
                variant === 'danger' &&
                    'text-red-600 data-[highlighted]:bg-red-50 data-[highlighted]:text-red-700 dark:text-red-300 dark:data-[highlighted]:bg-red-500/15 dark:data-[highlighted]:text-red-300',
                props.class,
            )
        "
        @select="emit('select')"
    >
        <component
            :is="external ? 'a' : Link"
            v-if="href"
            :href="href"
            :target="external ? '_blank' : undefined"
            class="flex w-full items-center gap-2"
        >
            <Icon v-if="icon" :name="icon" :variant="iconVariant" class="text-zinc-400 dark:text-zinc-400" />
            <slot />
        </component>
        <template v-else>
            <Icon
                v-if="icon"
                :name="icon"
                :variant="iconVariant"
                :class="variant === 'danger' ? 'text-red-500 dark:text-red-300' : 'text-zinc-400'"
            />
            <slot />
        </template>
    </DropdownMenuItem>
</template>
