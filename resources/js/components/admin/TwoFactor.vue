<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { Badge, Button, Callout, Heading, Input, Modal, ModalClose, Spacer, Text } from '@/components/ui';
import { modal } from '@/lib/modals';

export interface TwoFactorState {
    confirmed: boolean;
    awaiting: boolean;
    qr_code: string | null;
    setup_key: string | null;
    recovery_codes: string[];
}

defineProps<{ state: TwoFactorState }>();

const confirmation = useForm({ code: '' });
const disabling = useForm({ password: '' });
const revealing = useForm({ password: '' });

const options = { preserveScroll: true };

function enable(): void {
    router.post('/account/two-factor', {}, options);
}

function confirm(): void {
    confirmation.post('/account/two-factor/confirm', { ...options, onSuccess: () => confirmation.reset() });
}

function cancel(): void {
    router.post('/account/two-factor/cancel', {}, options);
}

function disable(): void {
    disabling.post('/account/two-factor/disable', {
        ...options,
        onSuccess: () => {
            disabling.reset();
            modal('disable-two-factor').close();
        },
        onFinish: () => disabling.reset(),
    });
}

function showCodes(): void {
    revealing.post('/account/two-factor/recovery-codes', {
        ...options,
        onSuccess: () => {
            revealing.reset();
            modal('show-recovery-codes').close();
        },
        onFinish: () => revealing.reset(),
    });
}

function regenerate(): void {
    router.post('/account/two-factor/recovery-codes/regenerate', {}, options);
}
</script>

<template>
    <div class="space-y-6">
        <div>
            <Heading size="lg" :level="2">Two-factor authentication</Heading>
            <Text class="mt-1">Require a code from your authenticator app when you sign in.</Text>
        </div>

        <template v-if="state.confirmed">
            <Badge color="green" icon="lock-closed">On</Badge>

            <div class="flex flex-wrap gap-3">
                <Button
                    v-if="state.recovery_codes.length === 0"
                    variant="subtle"
                    icon="key"
                    @click="modal('show-recovery-codes').show()"
                    >Show recovery codes</Button
                >
                <Button variant="danger" icon="lock-open" @click="modal('disable-two-factor').show()">Turn off</Button>
            </div>
        </template>

        <div v-else-if="state.awaiting" class="space-y-4">
            <Text>Scan this with your authenticator app, then enter the code it shows.</Text>

            <div data-two-factor-qr class="inline-flex rounded-lg bg-white p-3" v-html="state.qr_code" />

            <Input
                label="Setup key"
                :model-value="state.setup_key"
                readonly
                copyable
                description="Enter this by hand if you cannot scan the code."
            />

            <form class="flex flex-col gap-3 sm:flex-row sm:items-end" novalidate @submit.prevent="confirm">
                <Input
                    v-model="confirmation.code"
                    label="Code from your app"
                    inputmode="numeric"
                    autocomplete="one-time-code"
                    required
                    class="sm:max-w-48"
                    :error="confirmation.errors.code"
                />

                <div class="flex gap-3">
                    <Button type="submit" variant="primary" :loading="confirmation.processing">Confirm</Button>
                    <Button variant="ghost" type="button" @click="cancel">Cancel</Button>
                </div>
            </form>
        </div>

        <Button v-else variant="primary" icon="lock-closed" @click="enable">Turn on two-factor authentication</Button>

        <Callout v-if="state.recovery_codes.length > 0" icon="key" heading="Recovery codes">
            Save these somewhere safe. Each one works once if you lose your authenticator app.

            <div class="mt-3 grid grid-cols-2 gap-2 font-mono text-sm sm:grid-cols-4">
                <div v-for="code in state.recovery_codes" :key="code">{{ code }}</div>
            </div>

            <Button v-if="state.confirmed" variant="subtle" size="sm" icon="arrow-path" class="mt-4" @click="regenerate"
                >Generate new codes</Button
            >
        </Callout>

        <Modal label="Show recovery codes" name="show-recovery-codes">
            <form class="space-y-6" novalidate @submit.prevent="showCodes">
                <div>
                    <Heading size="lg">Show recovery codes</Heading>
                    <Text class="mt-2">Enter your password to see your recovery codes.</Text>
                </div>

                <Input
                    v-model="revealing.password"
                    type="password"
                    label="Password"
                    required
                    autocomplete="current-password"
                    viewable
                    :error="revealing.errors.password"
                />

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="revealing.processing">Show codes</Button>
                </div>
            </form>
        </Modal>

        <Modal label="Turn off two-factor authentication?" name="disable-two-factor">
            <form class="space-y-6" novalidate @submit.prevent="disable">
                <div>
                    <Heading size="lg">Turn off two-factor authentication?</Heading>
                    <Text class="mt-2">
                        You will only need your password to sign in. Enter your password to confirm.
                    </Text>
                </div>

                <Input
                    v-model="disabling.password"
                    type="password"
                    label="Password"
                    required
                    autocomplete="current-password"
                    viewable
                    :error="disabling.errors.password"
                />

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="danger" :loading="disabling.processing">Turn off</Button>
                </div>
            </form>
        </Modal>
    </div>
</template>
