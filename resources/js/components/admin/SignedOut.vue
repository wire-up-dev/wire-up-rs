<script setup lang="ts">
import { Button, Modal, ModalClose, Spacer, Text } from '@/components/ui';
import { signedOut } from '@/lib/connection';
</script>

<template>
    <Modal v-model:open="signedOut" heading="You’re signed out" class="min-w-88 md:max-w-md">
        <Text
            >This wasn’t saved, but your changes are still on this page. Use a new tab to sign in, then try again
            here.</Text
        >
        <div class="mt-6 flex gap-3">
            <Spacer />
            <ModalClose>
                <Button variant="ghost">Close</Button>
            </ModalClose>
            <Button variant="primary" href="/login" external target="_blank" @click="signedOut = false">Sign in</Button>
        </div>
    </Modal>
</template>
