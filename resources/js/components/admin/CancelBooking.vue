<script setup lang="ts">
import { computed } from 'vue';
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';
import { noEmailReason } from '@/lib/contact';

const props = defineProps<{
    name?: string | null;
    email?: string | null;
    emails: boolean;
    refundable: boolean;
    sending: boolean;
}>();

const outcome = computed(() => {
    if (props.emails && props.email) {
        return 'The customer gets an email saying it’s cancelled.';
    }
    if (!props.name && !props.email) {
        return 'The time becomes free again.';
    }

    return `${props.name ?? 'The customer'} won’t get an email, because ${noEmailReason(props.email)}. Let them know yourself.`;
});

defineEmits<{ confirm: [] }>();
</script>

<template>
    <Modal name="cancel-booking" heading="Cancel this booking?">
        <Text>{{ outcome }}</Text>
        <Text v-if="refundable" class="mt-2">The payment isn’t refunded automatically. Refund it from the order.</Text>
        <div class="mt-6 flex gap-3">
            <Spacer />
            <ModalClose>
                <Button variant="ghost">Keep it</Button>
            </ModalClose>
            <Button variant="danger" :loading="sending" @click="$emit('confirm')">Cancel booking</Button>
        </div>
    </Modal>
</template>
