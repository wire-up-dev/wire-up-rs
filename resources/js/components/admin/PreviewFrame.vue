<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { Button, Text } from '@/components/ui';
import { holdStill } from '@/lib/still-page';

const props = defineProps<{
    src: string;
    title: string;
    shareLink?: string | null;
    shareDays?: number;
    still?: boolean;
}>();

const emit = defineEmits<{ close: []; share: [] }>();

const devices = [
    { key: 'desktop', label: 'Desktop', icon: 'computer-desktop', width: '100%' },
    { key: 'tablet', label: 'Tablet', icon: 'device-tablet', width: '768px' },
    { key: 'mobile', label: 'Mobile', icon: 'device-phone-mobile', width: 'min(375px, 100%)' },
] as const;

const device = ref<(typeof devices)[number]>(window.matchMedia('(width < 48rem)').matches ? devices[2] : devices[0]);
const copied = ref(false);

function share(): void {
    if (!props.shareLink) {
        return;
    }

    void navigator.clipboard.writeText(props.shareLink);
    emit('share');
    copied.value = true;
    window.setTimeout(() => {
        copied.value = false;
    }, 1600);
}

function closeOnEscape(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
        emit('close');
    }
}

onMounted(() => {
    document.body.classList.add('overflow-hidden');
    window.addEventListener('keydown', closeOnEscape);
});

onBeforeUnmount(() => {
    document.body.classList.remove('overflow-hidden');
    window.removeEventListener('keydown', closeOnEscape);
});
</script>

<template>
    <Teleport to="body">
        <div class="fixed inset-0 z-50 flex flex-col bg-zinc-100 dark:bg-zinc-900">
            <div
                class="flex items-center justify-between gap-4 border-b border-zinc-200 bg-white px-4 py-2 dark:border-white/10 dark:bg-zinc-800"
            >
                <Button type="button" size="sm" variant="subtle" icon="x-mark" @click="emit('close')">Close</Button>

                <div class="flex items-center gap-1">
                    <Button
                        v-for="option in devices"
                        :key="option.key"
                        type="button"
                        size="sm"
                        variant="subtle"
                        :icon="option.icon"
                        square
                        :tooltip="option.label"
                        :data-active="device.key === option.key"
                        class="data-[active=true]:text-accent"
                        @click="device = option"
                    />
                </div>

                <div class="flex items-center gap-3">
                    <Text size="sm" class="hidden sm:block">Preview</Text>
                    <Button
                        v-if="shareLink"
                        type="button"
                        size="sm"
                        variant="subtle"
                        :icon="copied ? 'check' : 'share'"
                        square
                        :tooltip="
                            copied
                                ? 'Link copied'
                                : `Share a link anyone can open to see this draft, good for ${shareDays ?? 7} days.`
                        "
                        tooltip-position="left"
                        @click="share"
                    />
                </div>
            </div>

            <div class="flex-1 overflow-y-auto p-4">
                <div class="mx-auto h-full transition-[width] duration-200" :style="{ width: device.width }">
                    <iframe
                        :src="src"
                        :title="title"
                        @load="still && holdStill($event.target as HTMLIFrameElement)"
                        class="h-full w-full rounded-lg border border-zinc-200 bg-white scheme-light shadow-sm dark:border-white/10 dark:bg-zinc-900 dark:scheme-dark"
                    ></iframe>
                </div>
            </div>
        </div>
    </Teleport>
</template>
