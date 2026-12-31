<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { watch } from 'vue';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration } from '@/components/admin/integrations/connect';
import { Badge, Heading, Input, Modal, Separator, Text } from '@/components/ui';

const props = defineProps<{
    state: {
        connected: boolean;
        live: boolean;
        publishable_key: string;
        hint: string;
        webhook_automatic: boolean;
        webhook_url: string;
    };
    canEdit: boolean;
}>();

const form = useForm({
    stripe_publishable_key: props.state.publishable_key,
    stripe_secret_key: '',
    stripe_webhook_secret: '',
});
const { open, unreadable, save, disconnect } = useIntegration('stripe', form, [
    'stripe_secret_key',
    'stripe_webhook_secret',
]);

watch(
    () => props.state.connected,
    (connected) => {
        if (!connected) {
            form.stripe_publishable_key = '';
        }
    },
);
</script>

<template>
    <IntegrationCard
        name="Stripe"
        description="Take payments for products and subscriptions."
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <svg viewBox="0 0 32 32" class="size-7" xmlns="http://www.w3.org/2000/svg">
                <rect width="32" height="32" rx="6" fill="#635BFF" />
                <path
                    fill="#fff"
                    d="M14.9 12.6c0-.9.8-1.3 2-1.3 1.8 0 4 .5 5.8 1.5V7.3a15.4 15.4 0 0 0-5.8-1.1c-4.7 0-7.9 2.5-7.9 6.6 0 6.4 8.8 5.4 8.8 8.2 0 1.1-.9 1.4-2.2 1.4-1.9 0-4.4-.8-6.3-1.9v5.6c2.1.9 4.3 1.3 6.3 1.3 4.8 0 8.2-2.4 8.2-6.6-.1-6.9-8.9-5.7-8.9-8.2Z"
                />
            </svg>
        </template>
        <template #badge>
            <Badge v-if="state.connected" size="sm" :color="state.live ? 'green' : 'amber'" data-stripe-mode>{{
                state.live ? 'Live' : 'Test mode'
            }}</Badge>
        </template>
    </IntegrationCard>

    <Modal :label="state.connected ? 'Stripe' : 'Connect Stripe'" v-model:open="open" class="w-full md:max-w-lg">
        <form class="space-y-6" data-stripe-form @submit.prevent="save">
            <div>
                <Heading size="lg">{{ state.connected ? 'Stripe' : 'Connect Stripe' }}</Heading>
                <Text class="mt-2">Find both keys in your Stripe dashboard under Developers → API keys.</Text>
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Input
                v-model="form.stripe_publishable_key"
                label="Publishable key"
                placeholder="pk_test_…"
                :error="form.errors.stripe_publishable_key"
            />

            <Input
                v-model="form.stripe_secret_key"
                type="password"
                viewable
                label="Secret key"
                :placeholder="state.hint || 'sk_test_…'"
                :description="state.hint ? 'Leave blank to keep the saved key.' : undefined"
                :error="form.errors.stripe_secret_key"
            />

            <Separator variant="subtle" />

            <Text v-if="state.webhook_automatic">Stripe sends payment updates to this site automatically.</Text>
            <div v-else class="space-y-4">
                <Input
                    :model-value="state.webhook_url"
                    readonly
                    copyable
                    label="Webhook URL"
                    description="Set up automatically when this site is publicly reachable. Otherwise add this URL as a webhook in Stripe and paste its signing secret below."
                />

                <Input
                    v-model="form.stripe_webhook_secret"
                    type="password"
                    viewable
                    label="Webhook signing secret"
                    placeholder="whsec_…"
                    :error="form.errors.stripe_webhook_secret"
                />
            </div>

            <IntegrationActions
                v-if="canEdit"
                name="Stripe"
                effect="Customers can’t pay on your site until you connect it again. You’ll need both keys for that."
                :connected="state.connected"
                :saving="form.processing"
                @disconnect="disconnect"
            />
        </form>
    </Modal>
</template>
