<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration } from '@/components/admin/integrations/connect';
import { Heading, Input, Modal, Text } from '@/components/ui';

defineProps<{ state: { connected: boolean; hint: string }; canEdit: boolean }>();

const placeholder = 'https://hooks.slack.com/services/…';
const docs = 'https://api.slack.com/messaging/webhooks';
const form = useForm({ slack_webhook_url: '' });
const { open, unreadable, testing, save, test, disconnect } = useIntegration('slack', form, ['slack_webhook_url']);
</script>

<template>
    <IntegrationCard
        name="Slack"
        description="Get a Slack message when someone submits a form."
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <svg viewBox="0 0 122.8 122.8" class="size-6" xmlns="http://www.w3.org/2000/svg">
                <path
                    fill="#E01E5A"
                    d="M25.8 77.6c0 7.1-5.8 12.9-12.9 12.9S0 84.7 0 77.6s5.8-12.9 12.9-12.9h12.9v12.9zm6.5 0c0-7.1 5.8-12.9 12.9-12.9s12.9 5.8 12.9 12.9v32.3c0 7.1-5.8 12.9-12.9 12.9s-12.9-5.8-12.9-12.9V77.6z"
                />
                <path
                    fill="#36C5F0"
                    d="M45.2 25.8c-7.1 0-12.9-5.8-12.9-12.9S38.1 0 45.2 0s12.9 5.8 12.9 12.9v12.9H45.2zm0 6.5c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9H12.9C5.8 58.1 0 52.3 0 45.2s5.8-12.9 12.9-12.9h32.3z"
                />
                <path
                    fill="#2EB67D"
                    d="M97 45.2c0-7.1 5.8-12.9 12.9-12.9s12.9 5.8 12.9 12.9-5.8 12.9-12.9 12.9H97V45.2zm-6.5 0c0 7.1-5.8 12.9-12.9 12.9s-12.9-5.8-12.9-12.9V12.9C64.7 5.8 70.5 0 77.6 0s12.9 5.8 12.9 12.9v32.3z"
                />
                <path
                    fill="#ECB22E"
                    d="M77.6 97c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9-12.9-5.8-12.9-12.9V97h12.9zm0-6.5c-7.1 0-12.9-5.8-12.9-12.9s5.8-12.9 12.9-12.9h32.3c7.1 0 12.9 5.8 12.9 12.9s-5.8 12.9-12.9 12.9H77.6z"
                />
            </svg>
        </template>
    </IntegrationCard>

    <Modal :label="state.connected ? 'Slack' : 'Connect Slack'" v-model:open="open" class="w-full md:max-w-lg">
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">{{ state.connected ? 'Slack' : 'Connect Slack' }}</Heading>
                <Text class="mt-2"
                    >Posts a message with the submitted details every time a form is filled in. Create an
                    <a :href="docs" target="_blank" rel="noopener noreferrer" class="underline">incoming webhook</a> in
                    your Slack workspace — you pick the channel there — and paste the URL.</Text
                >
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Input
                v-model="form.slack_webhook_url"
                type="password"
                viewable
                label="Slack webhook URL"
                :placeholder="state.connected ? state.hint : placeholder"
                :description="state.connected ? 'Leave blank to keep the saved webhook.' : undefined"
                :error="form.errors.slack_webhook_url"
            />

            <IntegrationActions
                v-if="canEdit"
                name="Slack"
                effect="You won’t get Slack messages about new form submissions. You’ll need the webhook URL to connect it again."
                :connected="state.connected"
                test="Posts a test message to your Slack channel"
                :testing="testing"
                :saving="form.processing"
                @disconnect="disconnect"
                @test="test"
            />
        </form>
    </Modal>
</template>
