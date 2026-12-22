<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { Button, Callout, Modal, ModalClose, Spacer, Text } from '@/components/ui';
import type { SavedDraft } from '@/lib/drafts';
import { relativeTime } from '@/lib/time';

const props = defineProps<{ draft: SavedDraft; url: string }>();

const confirming = ref(false);
const discarding = ref(false);

function discard(): void {
    router.delete(props.url, {
        preserveScroll: true,
        preserveState: false,
        onStart: () => (discarding.value = true),
        onFinish: () => (discarding.value = false),
    });
}
</script>

<template>
    <Callout variant="warning" icon="pencil-square" heading="You have unpublished changes" data-draft-notice>
        Saved {{ draft.saved_at ? relativeTime(draft.saved_at) : '' }} by {{ draft.author }}.
        <template v-if="draft.live_changed">
            The live version has changed since this draft was started. Publishing replaces those changes.
        </template>
        <template #actions>
            <Button size="sm" @click="confirming = true">Discard draft</Button>
        </template>
    </Callout>

    <Modal v-model:open="confirming" heading="Discard this draft?" class="md:max-w-md">
        <div class="grid gap-6">
            <Text>The unpublished changes will be deleted. This can’t be undone.</Text>
            <div class="flex gap-2">
                <Spacer />
                <ModalClose>
                    <Button type="button" variant="ghost">Cancel</Button>
                </ModalClose>
                <Button type="button" variant="danger" :loading="discarding" @click="discard">Discard</Button>
            </div>
        </div>
    </Modal>
</template>
