<script setup lang="ts">
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';

defineProps<{ emailed: boolean; refundable: boolean }>();

defineEmits<{ confirm: [] }>();
</script>

<template>
    <Modal name="cancel-booking" heading="Cancel this booking?" class="min-w-88">
        <Text>{{
            emailed ? 'The customer gets an email saying it’s cancelled.' : 'The time becomes free again.'
        }}</Text>
        <Text v-if="refundable" class="mt-2">The payment isn’t refunded automatically. Refund it from the order.</Text>
        <div class="mt-6 flex gap-3">
            <Spacer />
            <ModalClose>
                <Button variant="ghost">Keep it</Button>
            </ModalClose>
            <Button variant="danger" @click="$emit('confirm')">Cancel booking</Button>
        </div>
    </Modal>
</template>
