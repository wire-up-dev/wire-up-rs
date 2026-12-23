<script setup lang="ts">
import DiscardButton from '@/components/admin/DiscardButton.vue';
import { Button, Callout } from '@/components/ui';
import type { KeptChanges } from '@/lib/autosave';
import { relativeTime } from '@/lib/time';

defineProps<{
    kept: KeptChanges;
    publishing: boolean;
    showUrl: string;
    url: string;
    before: () => Promise<void>;
}>();
</script>

<template>
    <Callout
        variant="warning"
        icon="clock"
        :heading="kept.shown ? 'These are your unsaved changes' : 'You have unsaved changes'"
        data-kept-notice
    >
        <template v-if="kept.shown">
            Autosaved {{ relativeTime(kept.saved_at) }}. Only you see them until you
            {{ publishing ? 'save a draft or publish' : 'click Update' }}.
        </template>
        <template v-else>
            Autosaved {{ relativeTime(kept.saved_at) }}, before this was last saved. Autosave is off until you show or
            discard them.
        </template>
        <template #actions>
            <Button v-if="!kept.shown" size="sm" :href="showUrl">Show my changes</Button>
            <DiscardButton
                label="Discard"
                heading="Discard your changes?"
                text="Your unsaved changes will be deleted. This can’t be undone."
                :url="url"
                :before="before"
            />
        </template>
    </Callout>
</template>
