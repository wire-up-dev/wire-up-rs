<script setup lang="ts">
import { ref } from 'vue';
import { Button, Modal, ModalClose, Text } from '@/components/ui';

defineProps<{
    name: string;
    effect: string;
    connected: boolean;
    test?: string;
    testing?: boolean;
    saving?: boolean;
}>();
const emit = defineEmits<{ disconnect: []; test: [] }>();

const confirming = ref(false);

function disconnect(): void {
    confirming.value = false;
    emit('disconnect');
}
</script>

<template>
    <div class="flex items-center justify-between gap-4">
        <Button v-if="connected" variant="subtle" @click="confirming = true">Disconnect</Button>
        <span v-else />
        <div class="flex items-center gap-2">
            <Button v-if="test" :loading="testing" :tooltip="test" @click="$emit('test')">Test</Button>
            <Button type="submit" variant="primary" icon="check" :loading="saving && !testing">Save</Button>
        </div>
    </div>

    <Modal v-model:open="confirming" :heading="`Disconnect ${name}?`" class="md:w-96">
        <Text>{{ effect }}</Text>
        <div class="mt-6 flex justify-end gap-2">
            <ModalClose>
                <Button variant="ghost">Cancel</Button>
            </ModalClose>
            <Button variant="danger" @click="disconnect">Disconnect</Button>
        </div>
    </Modal>
</template>
