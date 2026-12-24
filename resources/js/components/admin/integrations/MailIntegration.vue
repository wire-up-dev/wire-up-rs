<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import { Button, Heading, Icon, Input, Modal, Select, Text } from '@/components/ui';

interface MailForm {
    provider: string;
    host: string;
    port: number | null;
    username: string;
    password: string;
    encryption: string;
    from_address: string;
    from_name: string;
}

interface MailProvider {
    key: string;
    label: string;
    host: string;
    port: number;
    encryption: string;
    username: string;
}

const props = defineProps<{
    mail: {
        connected: boolean;
        password_hint: string;
        test_recipient: string;
        providers: MailProvider[];
        form: MailForm;
    };
    canEdit: boolean;
}>();

const open = ref(false);
const testing = ref(false);
const form = useForm<MailForm>({ ...props.mail.form });

watch(
    () => form.provider,
    (key) => {
        const preset = props.mail.providers.find((provider) => provider.key === key);
        if (!preset || preset.key === 'custom') {
            return;
        }

        form.host = preset.host;
        form.port = preset.port;
        form.encryption = preset.encryption;
        form.username = preset.username;
    },
);

function save(): void {
    form.put('/admin/settings/integrations/mail', {
        preserveScroll: true,
        onSuccess: () => {
            form.password = '';
            open.value = false;
        },
    });
}

function test(): void {
    testing.value = true;
    form.post('/admin/settings/integrations/mail/test', {
        preserveScroll: true,
        preserveState: true,
        onFinish: () => {
            testing.value = false;
        },
    });
}

function disconnect(): void {
    router.delete('/admin/settings/integrations/mail', {
        preserveScroll: true,
        onSuccess: () => {
            form.defaults({ ...form.data(), host: '', username: '', password: '', from_address: '', from_name: '' });
            form.reset();
            open.value = false;
        },
    });
}
</script>

<template>
    <IntegrationCard
        name="Email"
        description="Send form notifications and system email through your own SMTP provider."
        :connected="mail.connected"
        @open="open = true"
    >
        <template #logo>
            <Icon name="envelope" class="size-6 text-accent" />
        </template>
    </IntegrationCard>

    <Modal label="Connect email (SMTP)" v-model:open="open" class="w-full md:max-w-lg">
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">Connect email (SMTP)</Heading>
                <Text class="mt-2"
                    >Pick a provider or choose Custom SMTP, then add your credentials. Form notifications and system
                    email will send from your account.</Text
                >
            </div>

            <Select v-model="form.provider" label="Provider" :error="form.errors.provider">
                <option v-for="provider in mail.providers" :key="provider.key" :value="provider.key">
                    {{ provider.label }}
                </option>
            </Select>

            <div v-if="form.provider === 'custom'" class="space-y-6">
                <Input v-model="form.host" label="SMTP host" placeholder="smtp.example.com" :error="form.errors.host" />
                <div class="grid grid-cols-2 gap-4">
                    <Input v-model.number="form.port" type="number" label="Port" :error="form.errors.port" />
                    <Select v-model="form.encryption" label="Encryption" :error="form.errors.encryption">
                        <option value="tls">TLS (STARTTLS)</option>
                        <option value="ssl">SSL</option>
                    </Select>
                </div>
            </div>

            <Input
                v-model="form.username"
                label="Username"
                placeholder="Usually your email address or API user"
                :error="form.errors.username"
            />
            <Input
                v-model="form.password"
                type="password"
                viewable
                label="Password or API key"
                :placeholder="mail.connected ? mail.password_hint : 'Paste your SMTP password or API key…'"
                :description="mail.connected ? 'Leave blank to keep the saved password.' : undefined"
                :error="form.errors.password"
            />

            <div class="grid gap-4 sm:grid-cols-2">
                <Input
                    v-model="form.from_address"
                    type="email"
                    label="From address"
                    placeholder="hello@yoursite.com"
                    :error="form.errors.from_address"
                />
                <Input
                    v-model="form.from_name"
                    label="From name"
                    placeholder="Your Site"
                    :error="form.errors.from_name"
                />
            </div>

            <div v-if="canEdit" class="flex items-center justify-between gap-4">
                <Button v-if="mail.connected" variant="subtle" @click="disconnect">Disconnect</Button>
                <span v-else />
                <div class="flex items-center gap-2">
                    <Button :loading="testing" :tooltip="`Sends a test message to ${mail.test_recipient}`" @click="test"
                        >Test</Button
                    >
                    <Button type="submit" variant="primary" icon="check" :loading="form.processing && !testing"
                        >Save</Button
                    >
                </div>
            </div>
        </form>
    </Modal>
</template>
