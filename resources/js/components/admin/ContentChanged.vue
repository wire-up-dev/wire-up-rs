<script setup lang="ts">
import { Button, Callout, Modal, ModalClose, Spacer, Text } from '@/components/ui';

defineProps<{ changed: boolean }>();

const open = defineModel<boolean>('open', { default: false });

function reload(): void {
    window.location.reload();
}
</script>

<template>
    <Callout
        v-if="changed"
        variant="warning"
        icon="arrow-path"
        heading="This was changed after you opened it"
        text="Someone else saved changes here. Reload to see them. Anything you haven’t saved will be lost."
        data-content-changed
    >
        <template #actions>
            <Button size="sm" @click="reload">Reload</Button>
        </template>
    </Callout>

    <Modal v-model:open="open" heading="This was changed after you opened it" class="md:max-w-md">
        <div class="grid gap-6">
            <Text
                >Your save was stopped so the changes saved since aren’t lost. Reload to see them. Anything you haven’t
                saved will be lost.</Text
            >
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
