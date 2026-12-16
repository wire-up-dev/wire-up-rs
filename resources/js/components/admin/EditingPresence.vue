<script setup lang="ts">
import { computed } from 'vue';
import { Avatar, Tooltip } from '@/components/ui';
import { editors } from '@/lib/presence';

const shown = computed(() => editors.value.slice(0, 3));
const extra = computed(() => editors.value.length - shown.value.length);
const hidden = computed(() =>
    editors.value
        .slice(shown.value.length)
        .map((editor) => editor.name)
        .join(', '),
);
const summary = computed(() =>
    editors.value.length === 1
        ? `${editors.value[0]?.name} is also editing`
        : `${editors.value.length} others are also editing`,
);
</script>

<template>
    <TransitionGroup
        tag="div"
        class="flex items-center -space-x-1.5"
        enter-active-class="transition duration-200 ease-out"
        enter-from-class="scale-75 opacity-0"
        leave-active-class="transition duration-150 ease-in"
        leave-to-class="scale-75 opacity-0"
        :aria-label="editors.length ? summary : undefined"
        data-editing-presence
    >
        <Tooltip v-for="editor in shown" :key="editor.id" :content="`${editor.name} is also editing`" position="bottom">
            <span class="relative block rounded-full ring-2 ring-zinc-50 dark:ring-zinc-900">
                <Avatar size="xs" circle :name="editor.name" :src="editor.photo_url" />
                <span
                    class="absolute -end-0.5 -bottom-0.5 size-2 rounded-full bg-brand ring-2 ring-zinc-50 dark:ring-zinc-900"
                />
            </span>
        </Tooltip>
        <Tooltip v-if="extra > 0" key="extra" :content="hidden" position="bottom">
            <span
                class="flex size-6 items-center justify-center rounded-full bg-zinc-200 text-[10px] font-medium text-zinc-700 ring-2 ring-zinc-50 dark:bg-zinc-700 dark:text-zinc-200 dark:ring-zinc-900"
                >+{{ extra }}</span
            >
        </Tooltip>
    </TransitionGroup>
</template>
