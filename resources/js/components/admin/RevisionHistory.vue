<script setup lang="ts">
import { ref, watch } from 'vue';
import { Badge, Button, Modal, Text } from '@/components/ui';
import { getJson } from '@/lib/http';
import { relativeTime } from '@/lib/time';
import { clearFailures, toast } from '@/lib/toast';
import { useClock } from '@/lib/clock';

const clock = useClock();

type Revision = { id: number; created_at: string | null; author: string; current: boolean };

const props = defineProps<{ url: string }>();
const emit = defineEmits<{ restore: [id: number] }>();
const open = defineModel<boolean>('open', { default: false });

const revisions = ref<Revision[] | null>(null);

watch(open, async (isOpen) => {
    if (!isOpen) {
        return;
    }

    revisions.value = null;
    clearFailures('history');

    try {
        revisions.value = await getJson<Revision[]>(props.url);
    } catch {
        open.value = false;
        toast({ text: 'The history could not be loaded. Try again.', variant: 'danger', about: 'history' });
    }
});

function fullDate(iso: string | null): string {
    return iso ? clock.dateTime(iso) : '';
}
</script>

<template>
    <Modal
        v-model:open="open"
        variant="flyout"
        heading="History"
        description="Restoring loads a version into the editor. Nothing changes until you save or publish."
        class="w-full md:w-96"
    >
        <div v-if="revisions" class="divide-y divide-zinc-100 dark:divide-white/10">
            <div v-for="revision in revisions" :key="revision.id" class="flex items-center justify-between gap-4 py-3">
                <div class="min-w-0">
                    <Text class="font-medium text-zinc-800 dark:text-white" :title="fullDate(revision.created_at)">
                        {{ revision.created_at ? relativeTime(revision.created_at) : '' }}
                    </Text>
                    <Text size="sm">{{ revision.author }}</Text>
                </div>

                <Badge v-if="revision.current" size="sm">Current</Badge>
                <Button v-else size="sm" @click="emit('restore', revision.id)">Restore</Button>
            </div>

            <Text v-if="revisions.length === 0"
                >No earlier versions yet. A copy is kept every time you update or publish.</Text
            >
        </div>
    </Modal>
</template>
