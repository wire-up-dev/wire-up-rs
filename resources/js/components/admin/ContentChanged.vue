<script setup lang="ts">
import { computed } from 'vue';
import { Button, Callout, Modal, ModalClose, Spacer, Text } from '@/components/ui';

const props = defineProps<{ changed: boolean; autosaves: boolean; before: () => Promise<void> }>();

const open = defineModel<boolean>('open', { default: false });

const unsaved = computed(() =>
    props.autosaves
        ? 'Your own changes are kept, and you can bring them back afterwards.'
        : 'Your latest changes aren’t autosaved, so copy them first.',
);

async function reload(): Promise<void> {
    await props.before();
    window.location.reload();
}
</script>

<template>
    <Callout
        v-if="changed"
        variant="warning"
        icon="arrow-path"
        heading="This was changed after you opened it"
        :text="`Someone else saved changes here. Reload to see them. ${unsaved}`"
        data-content-changed
    >
        <template #actions>
            <Button size="sm" @click="reload">Reload</Button>
        </template>
    </Callout>

    <Modal v-model:open="open" heading="This was changed after you opened it" class="md:max-w-md">
        <div class="grid gap-6">
            <Text>Your save was stopped so the changes saved since aren’t lost. Reload to see them. {{ unsaved }}</Text>
            <div class="flex gap-2">
                <Spacer />
                <ModalClose>
                    <Button type="button" variant="ghost">Keep editing</Button>
                </ModalClose>
                <Button type="button" variant="primary" @click="reload">Reload</Button>
            </div>
        </div>
    </Modal>
</template>
