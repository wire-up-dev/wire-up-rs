<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Button, Input } from '@/components/ui';
import AccountLayout from '@/layouts/AccountLayout.vue';

const form = useForm('post', '/account/password', { current_password: '', password: '', password_confirmation: '' });

function checkPassword(): void {
    if (form.password && form.password_confirmation) {
        form.validate('password');
    }
}

function update(): void {
    form.submit({ preserveScroll: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <AccountLayout title="Password">
        <form class="space-y-8" novalidate @submit.prevent="update">
            <Input
                v-model="form.current_password"
                type="password"
                label="Current password"
                aria-required="true"
                autocomplete="current-password"
                viewable
                :error="form.errors.current_password"
            />
            <Input
                v-model="form.password"
                type="password"
                label="New password"
                aria-required="true"
                autocomplete="new-password"
                viewable
                :error="form.errors.password"
                @blur="checkPassword"
            />
            <Input
                v-model="form.password_confirmation"
                type="password"
                label="Confirm password"
                aria-required="true"
                autocomplete="new-password"
                viewable
                @blur="checkPassword"
            />

            <Button variant="primary" type="submit" icon="check" :loading="form.processing" data-save>Save</Button>
        </form>
    </AccountLayout>
</template>
