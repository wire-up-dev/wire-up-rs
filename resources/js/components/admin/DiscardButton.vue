<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';

const props = defineProps<{ label: string; heading: string; text: string; url: string; before: () => Promise<void> }>();

const confirming = ref(false);
const discarding = ref(false);

async function discard(): Promise<void> {
    discarding.value = true;
    await props.before();
    router.delete(props.url, {
        preserveScroll: true,
        preserveState: false,
        onFinish: () => (discarding.value = false),
    });
}
</script>

<template>
    <Button size="sm" @click="confirming = true">{{ label }}</Button>

    <Modal v-model:open="confirming" :heading="heading" class="md:max-w-md">
        <div class="grid gap-6">
            <Text>{{ text }}</Text>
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
