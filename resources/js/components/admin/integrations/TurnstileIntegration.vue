<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration } from '@/components/admin/integrations/connect';
import { Heading, Icon, Input, Modal, Text } from '@/components/ui';

const props = defineProps<{ state: { connected: boolean; hint: string; site_key: string }; canEdit: boolean }>();

const dashboard = 'https://dash.cloudflare.com/?to=/:account/turnstile';
const form = useForm({ turnstile_site_key: props.state.site_key, turnstile_secret_key: '' });
const { open, unreadable, testing, save, test, disconnect } = useIntegration('turnstile', form, [
    'turnstile_secret_key',
]);
</script>

<template>
    <IntegrationCard
        name="Cloudflare Turnstile"
        description="Keep bots out of your forms and sign-in pages without a puzzle."
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <Icon name="shield-check" class="size-6 text-accent" />
        </template>
    </IntegrationCard>

    <Modal
        :label="state.connected ? 'Cloudflare Turnstile' : 'Connect Cloudflare Turnstile'"
        v-model:open="open"
        class="w-full md:max-w-lg"
    >
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">{{
                    state.connected ? 'Cloudflare Turnstile' : 'Connect Cloudflare Turnstile'
                }}</Heading>
                <Text class="mt-2"
                    >Checks that a person, not a bot, is sending the contact, newsletter, sign-in, sign-up and password
                    reset forms. Add this site in the
                    <a :href="dashboard" target="_blank" rel="noopener noreferrer" class="underline"
                        >Turnstile dashboard</a
                    >
                    and paste its keys.</Text
                >
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Input
                v-model="form.turnstile_site_key"
                label="Site key"
                placeholder="0x4AAAAAAA…"
                :error="form.errors.turnstile_site_key"
            />

            <Input
                v-model="form.turnstile_secret_key"
                type="password"
                viewable
                label="Secret key"
                :placeholder="state.connected ? state.hint : '0x4AAAAAAA…'"
                :description="state.connected ? 'Leave blank to keep the saved key.' : undefined"
                :error="form.errors.turnstile_secret_key"
            />

            <IntegrationActions
                v-if="canEdit"
                name="Cloudflare Turnstile"
                effect="Your forms and sign-in pages stop checking for bots. You’ll need the keys to connect it again."
                :connected="state.connected"
                test="Checks the secret key with Cloudflare"
                :testing="testing"
                :saving="form.processing"
                @disconnect="disconnect"
                @test="test"
            />
        </form>
    </Modal>
</template>
