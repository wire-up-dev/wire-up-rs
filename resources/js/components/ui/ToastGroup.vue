<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { nextTick, watch } from 'vue';
import { cn } from '@/lib/cn';
import {
    dismissToast,
    pauseToast,
    resumeToast,
    toastFlash,
    toasts,
    type FlashToast,
    type ToastItem,
    type ToastVariant,
} from '@/lib/toast';
import Icon from './Icon.vue';
import type { IconName } from './icons';

const props = withDefaults(
    defineProps<{
        position?: 'top center' | 'top right' | 'bottom right' | 'bottom center' | 'adaptive';
    }>(),
    { position: 'adaptive' },
);

const positions: Record<string, string> = {
    'top center': 'top-0 left-1/2 -translate-x-1/2 items-center',
    'top right': 'top-0 right-4 items-end',
    'bottom right': 'bottom-0 right-4 items-end',
    'bottom center': 'bottom-0 left-1/2 -translate-x-1/2 items-center',
    adaptive:
        'max-md:top-0 max-md:left-1/2 max-md:-translate-x-1/2 max-md:items-center md:right-0 md:bottom-0 md:items-end md:in-[body:has([data-save-bar].sticky)]:bottom-21 md:in-[body:has([data-side-card])]:right-[40vw]',
};

const icons: Record<ToastVariant, { name: IconName; class: string }> = {
    default: { name: 'information-circle', class: 'text-zinc-500 dark:text-zinc-300' },
    success: { name: 'check-circle', class: 'text-green-600 dark:text-green-400' },
    warning: { name: 'exclamation-triangle', class: 'text-amber-600 dark:text-amber-400' },
    danger: { name: 'exclamation-circle', class: 'text-red-600 dark:text-red-400' },
};

const page = usePage<{ toast?: FlashToast | null }>();

watch(() => page.props.toast, toastFlash, { immediate: true });

watch(
    () => toasts.length,
    async (count, before) => {
        const field = document.activeElement;

        if (count > before && field?.matches('main :is(input, textarea, select, button)')) {
            await nextTick();
            field.scrollIntoView({ block: 'nearest' });
        }
    },
);

function runAction(item: ToastItem) {
    item.action?.run();
    dismissToast(item.id);
}

function resumeUnlessUsed(item: ToastItem, event: MouseEvent | FocusEvent) {
    const message = event.currentTarget as HTMLElement;
    const next = event.relatedTarget as Node | null;

    if (
        event.type === 'focusout'
            ? message.contains(next) || message.matches(':hover')
            : message.matches(':focus-within')
    ) {
        return;
    }

    resumeToast(item);
}
</script>

<template>
    <div
        :class="
            cn(
                'pointer-events-none fixed z-[60] flex max-h-dvh w-full max-w-sm flex-col gap-2 overflow-y-auto p-4',
                positions[props.position],
            )
        "
        aria-live="polite"
        data-toasts
    >
        <TransitionGroup
            enter-active-class="transition duration-200 ease-out"
            enter-from-class="opacity-0 max-md:-translate-y-2 md:translate-y-2"
            leave-active-class="transition duration-150 ease-in"
            leave-to-class="opacity-0"
        >
            <div
                v-for="item in toasts"
                :key="item.id"
                class="pointer-events-auto relative flex w-full shrink-0 items-start gap-3 overflow-hidden rounded-lg border border-zinc-200 bg-white p-4 shadow-lg dark:border-white/10 dark:bg-zinc-700"
                :role="item.variant === 'danger' ? 'alert' : undefined"
                @mouseenter="pauseToast(item)"
                @mouseleave="resumeUnlessUsed(item, $event)"
                @focusin="pauseToast(item)"
                @focusout="resumeUnlessUsed(item, $event)"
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
                    <div
                        class="max-h-63 overflow-y-auto text-sm wrap-anywhere whitespace-pre-line text-zinc-600 dark:text-zinc-300"
                        v-text="item.text"
                    />
                </div>
                <button
                    v-if="item.action"
                    type="button"
                    class="relative -my-1 touch-target-y rounded-md px-1.5 py-1 text-sm font-medium text-zinc-800 underline underline-offset-4 hover:bg-zinc-800/5 dark:text-white dark:hover:bg-white/10"
                    @click="runAction(item)"
                >
                    {{ item.action.label }}
                </button>
                <button
                    type="button"
                    class="relative -m-1 touch-target rounded-md p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                    aria-label="Dismiss"
                    @click="dismissToast(item.id)"
                >
                    <Icon name="x-mark" variant="micro" />
                </button>
                <span
                    v-if="item.action && item.duration"
                    class="absolute inset-x-0 bottom-0 h-0.5 origin-left animate-toast-timer bg-brand/60 motion-reduce:hidden"
                    :style="{
                        animationDuration: `${item.duration}ms`,
                        animationPlayState: item.paused ? 'paused' : 'running',
                    }"
                />
            </div>
        </TransitionGroup>
    </div>
</template>
