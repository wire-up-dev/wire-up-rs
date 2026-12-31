<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { reactive, ref } from 'vue';
import {
    Badge,
    Button,
    Heading,
    Input,
    Modal,
    ModalClose,
    Radio,
    RadioGroup,
    Select,
    SelectOption,
    Spacer,
    Text,
} from '@/components/ui';
import { ValidationFailed, postJson } from '@/lib/http';
import { modal } from '@/lib/modals';
import { relativeTime, showDay } from '@/lib/time';

export interface AccessTokenState {
    list: {
        id: number;
        name: string;
        access: string;
        access_label: string;
        expired: boolean;
        expires_at: string;
        last_used_at: string | null;
    }[];
    access: { value: string; label: string; description: string }[];
    days: number[];
    impersonating: boolean;
}

defineProps<{ tokens: AccessTokenState }>();

const dayLabels: Record<number, string> = { 30: 'In 30 days', 90: 'In 90 days', 365: 'In a year' };

const blank = () => ({ name: '', access: 'read', days: 30, password: '' });
const form = reactive(blank());
const errors = ref<Record<string, string>>({});
const creating = ref(false);
const created = ref<{ token: string; command: string } | null>(null);
const revokingId = ref<number | null>(null);

async function create(): Promise<void> {
    creating.value = true;
    errors.value = {};

    try {
        created.value = await postJson<{ token: string; command: string }>('/admin/account/tokens', { ...form });
        Object.assign(form, blank());
        modal('create-token').close();
        modal('token-created').show();
    } catch (error) {
        errors.value =
            error instanceof ValidationFailed ? error.errors : { name: "The token couldn't be created. Try again." };
    } finally {
        creating.value = false;
    }
}

function done(): void {
    created.value = null;
    modal('token-created').close();
    router.reload({ only: ['tokens'] });
}

function confirmRevoke(id: number): void {
    revokingId.value = id;
    modal('revoke-token').show();
}

function revoke(): void {
    router.delete(`/admin/account/tokens/${revokingId.value}`, {
        preserveScroll: true,
        onSuccess: () => modal('revoke-token').close(),
    });
}
</script>

<template>
    <div class="space-y-6">
        <div>
            <Heading size="lg" :level="2">MCP tokens</Heading>
            <Text class="mt-1">Let AI tools such as Claude Code and Cursor work on this site as you.</Text>
        </div>

        <div v-if="tokens.list.length > 0" class="divide-y divide-zinc-800/10 dark:divide-white/10">
            <div v-for="token in tokens.list" :key="token.id" class="flex items-center justify-between gap-4 py-3">
                <div class="min-w-0">
                    <div class="flex items-center gap-2">
                        <Heading class="truncate">{{ token.name }}</Heading>
                        <Badge :color="token.access === 'full' ? 'amber' : 'zinc'" size="sm" variant="pill">{{
                            token.access_label
                        }}</Badge>
                    </div>
                    <Text size="sm">
                        {{ token.expired ? 'Expired' : `Expires ${showDay(new Date(token.expires_at))}` }} ·
                        {{ token.last_used_at ? `Last used ${relativeTime(token.last_used_at)}` : 'Never used' }}
                    </Text>
                </div>

                <Button variant="subtle" size="sm" icon="trash" @click="confirmRevoke(token.id)">Revoke</Button>
            </div>
        </div>

        <Text v-if="tokens.impersonating">Tokens can’t be made while you are signed in as someone else.</Text>
        <div v-else>
            <Button variant="primary" icon="key" @click="modal('create-token').show()">Create a token</Button>
        </div>

        <Modal label="Create a token" name="create-token" class="w-full md:max-w-md">
            <form class="space-y-6" novalidate @submit.prevent="create">
                <Heading size="lg">Create a token</Heading>

                <Input
                    v-model="form.name"
                    label="Name"
                    placeholder="Claude Code on my laptop"
                    maxlength="255"
                    required
                    :error="errors.name"
                />

                <RadioGroup v-model="form.access" label="Access" :error="errors.access">
                    <Radio
                        v-for="level in tokens.access"
                        :key="level.value"
                        :value="level.value"
                        :label="level.label"
                        :description="level.description"
                    />
                </RadioGroup>

                <Select v-model="form.days" label="Expires" :error="errors.days">
                    <SelectOption v-for="days in tokens.days" :key="days" :value="days">{{
                        dayLabels[days] ?? `In ${days} days`
                    }}</SelectOption>
                </Select>

                <Input
                    v-model="form.password"
                    type="password"
                    label="Password"
                    required
                    autocomplete="current-password"
                    viewable
                    :error="errors.password"
                />

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="primary" :loading="creating">Create</Button>
                </div>
            </form>
        </Modal>

        <Modal
            label="Copy your token"
            name="token-created"
            class="w-full md:max-w-lg"
            :dismissible="false"
            :closable="false"
        >
            <div class="space-y-6">
                <div>
                    <Heading size="lg">Copy your token</Heading>
                    <Text class="mt-2">You won’t see it again.</Text>
                </div>

                <template v-if="created">
                    <Input :model-value="created.token" label="Token" readonly copyable />
                    <Input :model-value="created.command" label="Add it to Claude Code" readonly copyable />
                </template>

                <div class="flex">
                    <Spacer />
                    <Button variant="primary" @click="done">Done</Button>
                </div>
            </div>
        </Modal>

        <Modal label="Revoke this token?" name="revoke-token">
            <form class="space-y-6" novalidate @submit.prevent="revoke">
                <div>
                    <Heading size="lg">Revoke this token?</Heading>
                    <Text class="mt-2">Tools using it will stop working straight away.</Text>
                </div>

                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="danger">Revoke</Button>
                </div>
            </form>
        </Modal>
    </div>
</template>
