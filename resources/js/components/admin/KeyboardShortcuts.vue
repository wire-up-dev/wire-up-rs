<script setup lang="ts">
import { Link as InertiaLink } from '@inertiajs/vue3';
import { Modal, Text } from '@/components/ui';
import { modal } from '@/lib/modals';
import type { Shortcut } from '@/lib/shortcuts';

defineProps<{ shortcuts: Shortcut[]; singleKeys: boolean }>();
</script>

<template>
    <Modal name="shortcuts" heading="Keyboard shortcuts" class="w-full sm:max-w-md">
        <ul class="grid gap-1" data-shortcuts>
            <li
                v-for="shortcut in shortcuts"
                :key="shortcut.keys.join(' ')"
                class="flex items-center justify-between gap-4 py-1.5 text-sm text-zinc-700 dark:text-zinc-300"
            >
                <span>{{ shortcut.label }}</span>
                <span class="flex items-center gap-1">
                    <template v-for="(key, index) in shortcut.keys" :key="key">
                        <span v-if="index > 0" class="text-xs text-zinc-500 dark:text-zinc-400">then</span>
                        <kbd
                            class="inline-flex min-w-6 items-center justify-center rounded-md border border-zinc-200 bg-zinc-50 px-1.5 py-0.5 font-sans text-xs font-medium text-zinc-700 shadow-xs dark:border-white/10 dark:bg-white/5 dark:text-zinc-200"
                            >{{ key }}</kbd
                        >
                    </template>
                </span>
            </li>
        </ul>
        <Text size="sm" variant="subtle" class="mt-4">
            {{ singleKeys ? 'Turn off single-key shortcuts in' : 'Single-key shortcuts are off. Turn them on in' }}
            <InertiaLink href="/admin/account/appearance" class="underline" @click="modal('shortcuts').close()"
                >Account → Appearance</InertiaLink
            >.
        </Text>
    </Modal>
</template>
