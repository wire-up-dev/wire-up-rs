<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useLinkedDialog, useUnreadable } from '@/components/admin/integrations/connect';
import { Heading, Icon, Input, Link, Modal, Select, Text } from '@/components/ui';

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

interface Hint {
    password: string;
    username?: string;
    before?: string;
    link: string;
    href: string;
    after: string;
}

const hints: Record<string, Hint> = {
    gmail: {
        password: 'App password',
        username: 'Your full Gmail address',
        before: 'Your normal Gmail password won’t work here. Turn on 2-Step Verification in your Google account, then',
        link: 'create an app password',
        href: 'https://myaccount.google.com/apppasswords',
        after: '.',
    },
    sendgrid: {
        password: 'API key',
        link: 'Create an API key',
        href: 'https://app.sendgrid.com/settings/api_keys',
        after: ' that can send mail. The username is always “apikey”.',
    },
    mailgun: {
        password: 'SMTP password',
        username: 'postmaster@mg.yoursite.com',
        before: 'Use the SMTP login of your sending domain, not an API key. Find it in',
        link: 'Mailgun',
        href: 'https://app.mailgun.com/',
        after: ' under Sending, Domain settings, SMTP credentials. If the domain is in the EU, choose Custom SMTP with the host smtp.eu.mailgun.org.',
    },
    mandrill: {
        password: 'API key',
        username: 'Your account email',
        before: 'Mandrill is now called Mailchimp Transactional. Use',
        link: 'an API key from its settings',
        href: 'https://mandrillapp.com/settings/index',
        after: ', not your login password.',
    },
    resend: {
        password: 'API key',
        link: 'Create an API key',
        href: 'https://resend.com/api-keys',
        after: '. The From address must be on a domain you verified in Resend. The username is always “resend”.',
    },
};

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
useLinkedDialog('mail', open);
const testing = ref(false);
const form = useForm<MailForm>({ ...props.mail.form });
const hint = computed<Hint | undefined>(() => hints[form.provider]);
const passwordLabel = computed(() => hint.value?.password ?? 'Password or API key');
const keepsPassword = computed(() => props.mail.connected && form.host.trim() === props.mail.form.host);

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

const unreadable = useUnreadable('mail');
</script>

<template>
    <IntegrationCard
        id="integration-mail"
        name="Email"
        description="Send form notifications and system email through your own SMTP provider."
        :connected="mail.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <Icon name="envelope" class="size-6 text-accent" />
        </template>
    </IntegrationCard>

    <Modal
        :label="mail.connected ? 'Email (SMTP)' : 'Connect email (SMTP)'"
        v-model:open="open"
        class="w-full md:max-w-lg"
    >
        <form class="space-y-6" novalidate @submit.prevent="save">
            <div>
                <Heading size="lg">{{ mail.connected ? 'Email (SMTP)' : 'Connect email (SMTP)' }}</Heading>
                <Text class="mt-2"
                    >Pick a provider or choose Custom SMTP, then add your credentials. Form notifications and system
                    email will send from your account.</Text
                >
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Select v-model="form.provider" label="Provider" :error="form.errors.provider">
                <option v-for="provider in mail.providers" :key="provider.key" :value="provider.key">
                    {{ provider.label }}
                </option>
            </Select>

            <Text v-if="hint" data-provider-hint
                >{{ hint.before }} <Link :href="hint.href" external>{{ hint.link }}</Link>{{ hint.after }}</Text
            >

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
                :placeholder="hint?.username ?? 'Usually your email address or API user'"
                :error="form.errors.username"
            />
            <Input
                v-model="form.password"
                type="password"
                viewable
                :label="passwordLabel"
                :placeholder="keepsPassword ? mail.password_hint : undefined"
                :description="keepsPassword ? 'Leave blank to keep the saved password.' : undefined"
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

            <IntegrationActions
                v-if="canEdit"
                name="email"
                effect="Your site can’t send any email until you set it up again, including order and booking messages, invitations and password resets."
                :connected="mail.connected"
                :test="`Sends a test message to ${mail.test_recipient}`"
                :testing="testing"
                :saving="form.processing"
                @disconnect="disconnect"
                @test="test"
            />
        </form>
    </Modal>
</template>
