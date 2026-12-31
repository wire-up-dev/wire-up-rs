<script setup lang="ts">
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';

defineProps<{ reference: string; sending: boolean }>();

defineEmits<{ confirm: [] }>();
</script>

<template>
    <Modal name="cancel-order" :heading="`Cancel order ${reference}?`">
        <Text>The customer can no longer pay for it, and its items go back on sale.</Text>
        <div class="mt-6 flex gap-3">
            <Spacer />
            <ModalClose>
                <Button variant="ghost">Keep it</Button>
            </ModalClose>
            <Button variant="danger" :loading="sending" @click="$emit('confirm')">Cancel order</Button>
        </div>
    </Modal>
</template>
