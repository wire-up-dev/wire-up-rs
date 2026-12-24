<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { Icon } from '@/components/ui';
import { mediaLibrary, uploadToLibrary } from '@/lib/media';

const active = ref(false);
let depth = 0;

function carriesFiles(event: DragEvent): boolean {
    return event.dataTransfer?.types.includes('Files') ?? false;
}

function handledElsewhere(event: DragEvent): boolean {
    const target = event.target instanceof Element ? event.target : null;

    return (
        event.defaultPrevented ||
        target?.closest('input[type="file"], [contenteditable="true"]') !== null ||
        (!mediaLibrary.open && document.querySelector('[role="dialog"]') !== null)
    );
}

function reset() {
    depth = 0;
    active.value = false;
}

function onDragEnter(event: DragEvent) {
    if (!carriesFiles(event)) {
        return;
    }

    depth++;
    active.value = !mediaLibrary.open && !handledElsewhere(event);
}

function onDragLeave(event: DragEvent) {
    if (carriesFiles(event) && --depth <= 0) {
        reset();
    }
}

function onDragOver(event: DragEvent) {
    if (carriesFiles(event) && !handledElsewhere(event)) {
        event.preventDefault();
    }
}

function onDrop(event: DragEvent) {
    const wasActive = active.value;
    reset();

    if (!carriesFiles(event) || handledElsewhere(event)) {
        return;
    }

    event.preventDefault();
    const files = Array.from(event.dataTransfer?.files ?? []);

    if (files.length > 0 && (wasActive || mediaLibrary.open)) {
        uploadToLibrary(files);
    }
}

onMounted(() => {
    window.addEventListener('dragenter', onDragEnter);
    window.addEventListener('dragleave', onDragLeave);
    window.addEventListener('dragover', onDragOver);
    window.addEventListener('drop', onDrop);
});

onBeforeUnmount(() => {
    window.removeEventListener('dragenter', onDragEnter);
    window.removeEventListener('dragleave', onDragLeave);
    window.removeEventListener('dragover', onDragOver);
    window.removeEventListener('drop', onDrop);
});
</script>

<template>
    <Transition
        enter-active-class="transition duration-150 ease-out"
        enter-from-class="opacity-0"
        leave-active-class="transition duration-100 ease-in"
        leave-to-class="opacity-0"
    >
        <div
            v-if="active"
            class="pointer-events-none fixed inset-0 z-[70] flex items-center justify-center bg-zinc-900/40 p-6 backdrop-blur-[2px]"
            data-drop-overlay
        >
            <div
                class="flex size-full flex-col items-center justify-center gap-3 rounded-2xl border-2 border-dashed border-brand bg-white/90 text-center dark:bg-zinc-900/90"
            >
                <div class="flex size-14 items-center justify-center rounded-full bg-brand/10 text-brand">
                    <Icon name="arrow-up-tray" class="size-7" />
                </div>
                <div class="text-base font-medium text-zinc-800 dark:text-white">Drop to upload</div>
                <div class="text-sm text-zinc-500 dark:text-zinc-300">Files go to the media library.</div>
            </div>
        </div>
    </Transition>
</template>
