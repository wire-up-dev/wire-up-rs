<script setup lang="ts">
import { Icon } from '@/components/ui';
import { cn } from '@/lib/cn';

const props = defineProps<{
    prefix: string;
    readonly?: boolean;
    error?: string;
}>();

const model = defineModel<string | null>({ default: '' });

function sanitize(event: Event): void {
    const input = event.target as HTMLInputElement;
    const value = input.value
        .toLowerCase()
        .replace(/[^a-z0-9-]/g, '')
        .replace(/-{2,}/g, '-');

    input.value = value;
    model.value = value;
}

function open(): void {
    window.open(props.prefix + (model.value ?? ''), '_blank');
}
</script>

<template>
    <div class="flex w-full rounded-lg shadow-xs">
        <span
            class="flex max-w-1/2 items-center truncate rounded-l-lg border border-r-0 border-zinc-200 border-b-zinc-300/80 bg-zinc-50 px-3 text-sm text-zinc-500 dark:border-white/10 dark:bg-white/5 dark:text-zinc-400"
            :title="prefix"
            >{{ prefix }}</span
        >
        <div class="relative min-w-0 flex-1">
            <input
                :value="model ?? ''"
                :readonly="readonly"
                :aria-invalid="error ? 'true' : undefined"
                :class="
                    cn(
                        'h-10 w-full rounded-r-lg border border-zinc-200 border-b-zinc-300/80 bg-white py-2 pr-10 pl-3 text-base text-zinc-700 sm:text-sm dark:border-white/10 dark:bg-white/10 dark:text-zinc-300',
                        'focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-accent-foreground focus:outline-hidden',
                        readonly && 'bg-zinc-50 text-zinc-500 dark:bg-white/5 dark:text-zinc-400',
                        error && 'border-red-500 dark:border-red-500',
                    )
                "
                @input="sanitize"
            />
            <button
                type="button"
                class="absolute top-1/2 right-2 -translate-y-1/2 rounded p-1 text-zinc-400 hover:text-zinc-800 dark:hover:text-white"
                aria-label="Open"
                @click="open"
            >
                <Icon name="arrow-up-right" variant="mini" />
            </button>
        </div>
    </div>
</template>
