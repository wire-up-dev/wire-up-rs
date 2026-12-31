<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import { Button, FieldError, Heading, Input, Modal, ModalClose, Spacer, Text } from '@/components/ui';
import { ValidationFailed, postJson } from '@/lib/http';
import { modal } from '@/lib/modals';
import { relativeTime, showDay } from '@/lib/time';
import { type CreationOptions, createPasskey, passkeysSupported } from '@/passkeys';

export interface PasskeyRow {
    id: number;
    name: string;
    created_at: string;
    last_used_at: string | null;
}

defineProps<{ passkeys: PasskeyRow[] }>();

const FAILED = "That passkey didn't work. Please try again.";
const DUPLICATE = 'This device already has a passkey for your account.';

const supported = passkeysSupported();
const adding = useForm({ name: '', password: '', credential: '' });
const removing = useForm({ password: '' });
const removingId = ref<number | null>(null);
const busy = ref(false);
const failure = ref<string | null>(null);

async function add(): Promise<void> {
    if (busy.value) {
        return;
    }

    busy.value = true;
    failure.value = null;
    adding.clearErrors();

    try {
        const options = await postJson<CreationOptions>('/user/passkeys/options', { password: adding.password });
        const credential = await createPasskey(options);

        if (!credential) {
            return;
        }

        adding.credential = credential;
        adding.post('/user/passkeys', {
            preserveScroll: true,
            onSuccess: () => {
                adding.reset();
                modal('add-passkey').close();
            },
        });
    } catch (error) {
        if (error instanceof ValidationFailed) {
            adding.setError('password', error.errors.password ?? FAILED);
        } else {
            failure.value = error instanceof DOMException && error.name === 'InvalidStateError' ? DUPLICATE : FAILED;
        }
    } finally {
        busy.value = false;
    }
}

function confirmRemoval(id: number): void {
    removingId.value = id;
    removing.reset();
    removing.clearErrors();
    modal('remove-passkey').show();
}

function remove(): void {
    removing.delete(`/user/passkeys/${removingId.value}`, {
        preserveScroll: true,
        onSuccess: () => {
            removing.reset();
            modal('remove-passkey').close();
        },
        onFinish: () => removing.reset(),
    });
}
</script>

<template>
    <div class="space-y-6">
        <div>
            <Heading size="lg" :level="2">Passkeys</Heading>
            <Text class="mt-1">Sign in with your fingerprint, face or device PIN instead of a password.</Text>
        </div>

        <div v-if="passkeys.length > 0" class="divide-y divide-zinc-800/10 dark:divide-white/10">
            <div v-for="passkey in passkeys" :key="passkey.id" class="flex items-center justify-between gap-4 py-3">
                <div class="min-w-0">
                    <Heading class="truncate">{{ passkey.name }}</Heading>
                    <Text size="sm">
                        Added {{ showDay(new Date(passkey.created_at)) }} ·
                        {{ passkey.last_used_at ? `Last used ${relativeTime(passkey.last_used_at)}` : 'Never used' }}
                    </Text>
                </div>

                <Button variant="subtle" size="sm" icon="trash" @click="confirmRemoval(passkey.id)">Remove</Button>
            </div>
        </div>

        <div v-if="supported">
            <Button variant="primary" icon="finger-print" @click="modal('add-passkey').show()">Add a passkey</Button>
        </div>
        <Text v-else>This browser can't create passkeys.</Text>

        <Modal label="Add a passkey" name="add-passkey">
            <form class="space-y-6" novalidate @submit.prevent="add">
                <div>
                    <Heading size="lg">Add a passkey</Heading>
                    <Text class="mt-2">Enter your password, then follow your browser's prompt.</Text>
                </div>

                <Input
                    v-model="adding.name"
                    label="Name"
                    badge="Optional"
                    placeholder="MacBook, iPhone…"
                    maxlength="255"
                    :error="adding.errors.name"
                />

                <Input
                    v-model="adding.password"
                    type="password"
                    label="Password"
                    required
                    autocomplete="current-password"
                    viewable
                    :error="adding.errors.password"
                />

                <FieldError :message="adding.errors.credential ?? failure ?? undefined" />

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="busy || adding.processing">Continue</Button>
                </div>
            </form>
        </Modal>

        <Modal label="Remove this passkey?" name="remove-passkey">
            <form class="space-y-6" novalidate @submit.prevent="remove">
                <div>
                    <Heading size="lg">Remove this passkey?</Heading>
                    <Text class="mt-2">
                        You won't be able to sign in with it any more. Enter your password to confirm.
                    </Text>
                </div>

                <Input
                    v-model="removing.password"
                    type="password"
                    label="Password"
                    required
                    autocomplete="current-password"
                    viewable
                    :error="removing.errors.password"
                />

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="danger" :loading="removing.processing">Remove</Button>
                </div>
            </form>
        </Modal>
    </div>
</template>
