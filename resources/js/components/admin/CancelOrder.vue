<script setup lang="ts">
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';

defineProps<{ reference: string }>();

defineEmits<{ confirm: [] }>();
</script>

<template>
    <Modal name="cancel-order" :heading="`Cancel order ${reference}?`" class="min-w-88">
        <Text>The customer can no longer pay for it, and its items go back on sale.</Text>
        <div class="mt-6 flex gap-3">
            <Spacer />
            <ModalClose>
                <Button variant="ghost">Keep it</Button>
            </ModalClose>
            <Button variant="danger" @click="$emit('confirm')">Cancel order</Button>
        </div>
    </Modal>
</template>
