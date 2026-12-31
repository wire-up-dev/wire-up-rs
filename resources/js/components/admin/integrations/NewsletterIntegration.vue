<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration } from '@/components/admin/integrations/connect';
import { Badge, Heading, Icon, Input, Modal, Select, Switch, Text } from '@/components/ui';

const props = defineProps<{
    state: {
        connected: boolean;
        provider_name: string | null;
        saved_provider: string | null;
        hint: string;
        providers: { value: string; label: string }[];
        double_opt_in_providers: string[];
        form: { provider: string; list_id: string; double_opt_in: boolean };
    };
    canEdit: boolean;
}>();

const form = useForm({
    newsletter_provider: props.state.form.provider,
    newsletter_api_key: '',
    newsletter_list_id: props.state.form.list_id,
    newsletter_double_opt_in: props.state.form.double_opt_in,
});
const { open, unreadable, testing, save, test, disconnect } = useIntegration('newsletter', form, [
    'newsletter_api_key',
]);

const keepsSavedKey = computed(() => props.state.saved_provider === form.newsletter_provider);
const usesList = computed(() => form.newsletter_provider !== 'buttondown');
const offersDoubleOptIn = computed(() => props.state.double_opt_in_providers.includes(form.newsletter_provider));
const apiKeyHelp = computed(() => {
    switch (form.newsletter_provider) {
        case 'mailchimp':
            return 'In Mailchimp under Profile → Extras → API keys.';
        case 'kit':
            return 'A V4 key, in Kit under Settings → Developer.';
        default:
            return 'In Buttondown under Settings → API.';
    }
});
const listLabel = computed(() => (form.newsletter_provider === 'kit' ? 'Form ID' : 'Audience ID'));
const listHelp = computed(() =>
    form.newsletter_provider === 'kit'
        ? 'The number in the form’s address in Kit.'
        : 'In Mailchimp under Audience → Settings → Audience name and defaults.',
);
</script>

<template>
    <IntegrationCard
        name="Newsletter"
        description="Add newsletter block sign-ups to Mailchimp, Kit or Buttondown."
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <Icon name="newspaper" class="size-6 text-accent" />
        </template>
        <template #badge>
            <Badge v-if="state.connected && state.provider_name" size="sm">{{ state.provider_name }}</Badge>
        </template>
    </IntegrationCard>

    <Modal
        :label="state.connected ? 'Newsletter' : 'Connect a newsletter'"
        v-model:open="open"
        class="w-full md:max-w-lg"
    >
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">{{ state.connected ? 'Newsletter' : 'Connect a newsletter' }}</Heading>
                <Text class="mt-2">Sign-ups stay in the Inbox and are added to your list too.</Text>
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Select v-model="form.newsletter_provider" label="Service" :error="form.errors.newsletter_provider">
                <option v-for="provider in state.providers" :key="provider.value" :value="provider.value">
                    {{ provider.label }}
                </option>
            </Select>

            <Input
                v-model="form.newsletter_api_key"
                type="password"
                viewable
                label="API key"
                :placeholder="keepsSavedKey ? state.hint : 'Paste your API key…'"
                :description="keepsSavedKey ? 'Leave blank to keep the saved key.' : apiKeyHelp"
                :error="form.errors.newsletter_api_key"
            />

            <Input
                v-if="usesList"
                v-model="form.newsletter_list_id"
                :label="listLabel"
                :description="listHelp"
                :error="form.errors.newsletter_list_id"
            />

            <Switch
                v-if="offersDoubleOptIn"
                v-model="form.newsletter_double_opt_in"
                label="Ask people to confirm their email"
                align="left"
            />

            <IntegrationActions
                v-if="canEdit"
                name="the newsletter"
                effect="New sign-ups stay in the Inbox but are no longer added to your list. You’ll need the API key to connect it again."
                :connected="state.connected"
                test="Checks the key and list with the service"
                :testing="testing"
                :saving="form.processing"
                @disconnect="disconnect"
                @test="test"
            />
        </form>
    </Modal>
</template>
