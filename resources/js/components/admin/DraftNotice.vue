<script setup lang="ts">
import DiscardButton from '@/components/admin/DiscardButton.vue';
import { Callout } from '@/components/ui';
import type { SavedDraft } from '@/lib/drafts';
import { relativeTime } from '@/lib/time';

defineProps<{ draft: SavedDraft; url: string; before: () => Promise<void> }>();
</script>

<template>
    <Callout variant="warning" icon="pencil-square" heading="You have unpublished changes" data-draft-notice>
        Saved {{ draft.saved_at ? relativeTime(draft.saved_at) : '' }} by {{ draft.author }}.
        <template v-if="draft.live_changed">
            The live version has changed since this draft was started. Publishing replaces those changes.
        </template>
        <template #actions>
            <DiscardButton
                label="Discard draft"
                heading="Discard this draft?"
                text="The unpublished changes will be deleted. This can’t be undone."
                :url="url"
                :before="before"
            />
        </template>
    </Callout>
</template>
