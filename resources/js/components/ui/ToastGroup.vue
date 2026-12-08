<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { watch } from 'vue';
import { cn } from '@/lib/cn';
import { dismissToast, toast, toasts, type ToastOptions, type ToastVariant } from '@/lib/toast';
import Icon from './Icon.vue';
import type { IconName } from './icons';

const props = withDefaults(
    defineProps<{
        position?: 'top center' | 'top right' | 'bottom right' | 'bottom center';
    }>(),
    { position: 'top center' },
);

const positions: Record<string, string> = {
    'top center': 'top-4 left-1/2 -translate-x-1/2 items-center',
    'top right': 'top-4 right-4 items-end',
    'bottom right': 'bottom-4 right-4 items-end',
    'bottom center': 'bottom-4 left-1/2 -translate-x-1/2 items-center',
};

const icons: Record<ToastVariant, { name: IconName; class: string }> = {
    default: { name: 'information-circle', class: 'text-zinc-500 dark:text-zinc-300' },
    success: { name: 'check-circle', class: 'text-green-600 dark:text-green-400' },
    warning: { name: 'exclamation-triangle', class: 'text-amber-600 dark:text-amber-400' },
    danger: { name: 'exclamation-circle', class: 'text-red-600 dark:text-red-400' },
};

const page = usePage<{ toast?: ToastOptions | null }>();

watch(
    () => page.props.toast,
    (flash) => {
        if (flash && flash.text) {
            toast(flash);
        }
    },
    { immediate: true, deep: true },
);
</script>

<template>
    <div
        :class="
            cn('pointer-events-none fixed z-[60] flex w-full max-w-sm flex-col gap-2 px-4', positions[props.position])
        "
        aria-live="polite"
    >
        <TransitionGroup
            enter-active-class="transition duration-200 ease-out"
            enter-from-class="opacity-0 -translate-y-2"
            leave-active-class="transition duration-150 ease-in"
            leave-to-class="opacity-0"
        >
            <div
                v-for="item in toasts"
                :key="item.id"
                class="pointer-events-auto flex w-full items-start gap-3 rounded-lg border border-zinc-200 bg-white p-4 shadow-lg dark:border-white/10 dark:bg-zinc-700"
                role="status"
            >
                <Icon
                    :name="icons[item.variant].name"
                    variant="mini"
                    :class="cn('mt-0.5', icons[item.variant].class)"
                />
                <div class="min-w-0 flex-1 grid gap-0.5">
                    <div v-if="item.heading" class="text-sm font-medium text-zinc-800 dark:text-white">
                        {{ item.heading }}
                    </div>
                    <div class="text-sm text-zinc-600 dark:text-zinc-300">{{ item.text }}</div>
                </div>
                <button
                    type="button"
                    class="-m-1 rounded-md p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                    aria-label="Dismiss"
                    @click="dismissToast(item.id)"
                >
                    <Icon name="x-mark" variant="micro" />
                </button>
            </div>
        </TransitionGroup>
    </div>
</template>
