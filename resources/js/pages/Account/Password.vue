<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Button, Input } from '@/components/ui';
import AccountLayout from '@/layouts/AccountLayout.vue';

const form = useForm({ current_password: '', password: '', password_confirmation: '' });

function update(): void {
    form.post('/account/password', { preserveScroll: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <AccountLayout title="Password">
        <form class="space-y-8" @submit.prevent="update">
            <Input
                v-model="form.current_password"
                type="password"
                label="Current password"
                required
                autocomplete="current-password"
                viewable
                :error="form.errors.current_password"
            />
            <Input
                v-model="form.password"
                type="password"
                label="New password"
                required
                autocomplete="new-password"
                viewable
                :error="form.errors.password"
            />
            <Input
                v-model="form.password_confirmation"
                type="password"
                label="Confirm Password"
                required
                autocomplete="new-password"
                viewable
            />

            <Button variant="primary" type="submit" :loading="form.processing">Update</Button>
        </form>
    </AccountLayout>
</template>
