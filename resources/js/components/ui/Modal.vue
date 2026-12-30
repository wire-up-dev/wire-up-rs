<script setup lang="ts">
import {
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogOverlay,
    DialogPortal,
    DialogRoot,
    DialogTitle,
    VisuallyHidden,
} from 'reka-ui';
import { computed, watch } from 'vue';
import { cn } from '@/lib/cn';
import { fields } from '@/lib/field';
import { isModalOpen, setModalOpen } from '@/lib/modals';
import Icon from './Icon.vue';

const props = withDefaults(
    defineProps<{
        name?: string;
        heading?: string;
        description?: string;
        label?: string;
        variant?: 'default' | 'flyout' | 'bare';
        position?: 'right' | 'left' | 'bottom';
        closable?: boolean;
        dismissible?: boolean;
        class?: string;
    }>(),
    { variant: 'default', position: 'right', closable: true, dismissible: true },
);

const open = defineModel<boolean>('open', { default: false });

const emit = defineEmits<{ close: []; closeAutoFocus: [event: Event] }>();

const isOpen = computed(() => (props.name ? isModalOpen(props.name) : open.value));

let menuButton: HTMLElement | null = null;

watch(
    isOpen,
    (now) => {
        if (now) {
            const menu = document.activeElement?.closest('[role="menu"]');
            menuButton = menu ? document.getElementById(menu.getAttribute('aria-labelledby') ?? '') : null;
        }
    },
    { flush: 'sync' },
);

function returnFocus(event: Event) {
    emit('closeAutoFocus', event);

    if (!event.defaultPrevented && menuButton?.isConnected) {
        event.preventDefault();
        menuButton.focus();
    }
}

function setOpen(value: boolean) {
    if (props.name) {
        setModalOpen(props.name, value);
    }

    open.value = value;

    if (!value) {
        emit('close');
    }
}

function focusFirst(event: Event) {
    const content = event.target as HTMLElement;
    const target = ['[autofocus]', `form :is(${fields})`, 'button:not([data-modal-x])']
        .map((selector) =>
            [...content.querySelectorAll<HTMLElement>(selector)].find((element) => element.checkVisibility()),
        )
        .find(Boolean);

    if (props.variant !== 'bare' && target) {
        event.preventDefault();
        target.focus();
    }
}

function outside(event: CustomEvent<{ originalEvent: Event }>) {
    const target = event.detail.originalEvent.target;

    if (!props.dismissible || (target instanceof Element && target.closest('[data-toasts]'))) {
        event.preventDefault();
    }
}

const flyoutPositions = {
    right: 'inset-y-0 right-0 h-full w-full max-w-md border-s data-[state=open]:slide-in-from-right',
    left: 'inset-y-0 left-0 h-full w-full max-w-md border-e data-[state=open]:slide-in-from-left',
    bottom: 'inset-x-0 bottom-0 w-full max-h-[85vh] border-t data-[state=open]:slide-in-from-bottom',
};
</script>

<template>
    <DialogRoot :open="isOpen" @update:open="setOpen">
        <DialogPortal>
            <DialogOverlay class="fixed inset-0 z-50 bg-black/10" />
            <DialogContent
                v-bind="description && variant !== 'bare' ? {} : { 'aria-describedby': undefined }"
                :class="
                    cn(
                        'fixed z-50 focus:outline-hidden',
                        variant === 'flyout' &&
                            cn(
                                'flex flex-col overflow-y-auto border-transparent bg-white p-8 dark:border-zinc-700 dark:bg-zinc-800',
                                flyoutPositions[position],
                            ),
                        variant === 'default' &&
                            'top-1/2 left-1/2 max-h-[calc(100vh-2rem)] w-[calc(100vw-2rem)] max-w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 overflow-y-auto rounded-xl bg-white p-6 shadow-lg ring ring-black/5 sm:w-auto sm:min-w-[22rem] dark:bg-zinc-800 dark:ring-zinc-700',
                        variant === 'bare' &&
                            'top-1/2 left-1/2 w-[calc(100vw-2rem)] -translate-x-1/2 -translate-y-1/2 sm:w-auto',
                        props.class,
                    )
                "
                @open-auto-focus="focusFirst"
                @close-auto-focus="returnFocus"
                @pointer-down-outside="outside"
                @interact-outside="outside"
            >
                <template v-if="variant !== 'bare'">
                    <div v-if="heading || description" class="mb-4 grid gap-1 pr-8">
                        <DialogTitle v-if="heading" class="text-base font-medium text-zinc-800 dark:text-white">{{
                            heading
                        }}</DialogTitle>
                        <DialogDescription v-if="description" class="text-sm text-zinc-500 dark:text-zinc-300">{{
                            description
                        }}</DialogDescription>
                    </div>
                    <VisuallyHidden v-else>
                        <DialogTitle>{{ label ?? 'Dialog' }}</DialogTitle>
                    </VisuallyHidden>
                    <DialogClose
                        v-if="closable"
                        class="absolute top-4 right-4 touch-target rounded-md p-1 text-zinc-400 hover:bg-zinc-800/5 hover:text-zinc-800 dark:hover:bg-white/10 dark:hover:text-white"
                        aria-label="Close"
                        data-modal-x
                    >
                        <Icon name="x-mark" variant="mini" />
                    </DialogClose>
                </template>
                <VisuallyHidden v-else>
                    <DialogTitle>{{ label ?? 'Dialog' }}</DialogTitle>
                </VisuallyHidden>
                <slot />
            </DialogContent>
        </DialogPortal>
    </DialogRoot>
</template>
