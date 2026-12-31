<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration, useLinkedDialog } from '@/components/admin/integrations/connect';
import { Heading, Input, Modal, Separator, Text, Textarea } from '@/components/ui';

const props = defineProps<{
    state: { connected: boolean; measurement_id: string; property_id: string; hint: string };
    canEdit: boolean;
}>();

const serviceAccounts = 'https://console.cloud.google.com/iam-admin/serviceaccounts';
const dataApi = 'https://console.cloud.google.com/apis/library/analyticsdata.googleapis.com';
const form = useForm({
    google_analytics_id: props.state.measurement_id,
    google_analytics_property_id: props.state.property_id,
    google_analytics_credentials: '',
});
const { open, unreadable, testing, save, test, disconnect } = useIntegration('google-analytics', form, [
    'google_analytics_credentials',
]);
useLinkedDialog('google-analytics', open);
</script>

<template>
    <IntegrationCard
        id="integration-google-analytics"
        name="Google Analytics"
        description="Add Google Analytics tracking to your public site."
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <svg viewBox="0 0 32 32" class="size-7" xmlns="http://www.w3.org/2000/svg">
                <rect x="20" y="4" width="8" height="24" rx="4" fill="#F9AB00" />
                <rect x="11" y="12" width="8" height="16" rx="4" fill="#E37400" />
                <circle cx="7" cy="24.5" r="3.5" fill="#E37400" />
            </svg>
        </template>
    </IntegrationCard>

    <Modal
        :label="state.connected ? 'Google Analytics' : 'Connect Google Analytics'"
        v-model:open="open"
        class="w-full md:max-w-lg"
    >
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">{{ state.connected ? 'Google Analytics' : 'Connect Google Analytics' }}</Heading>
                <Text class="mt-2"
                    >Adds the Google Analytics tracking snippet to your public site. Find this ID in your GA4 property’s
                    data stream settings.</Text
                >
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Input
                v-model="form.google_analytics_id"
                label="Google Analytics measurement ID"
                placeholder="G-XXXXXXXXXX"
                :error="form.errors.google_analytics_id"
            />

            <Separator variant="subtle" />

            <div class="space-y-4">
                <div>
                    <Heading>Analytics reports</Heading>
                    <Text class="mt-1"
                        >Optional. Shows visitor stats in the admin. Create a service account key in the
                        <a :href="serviceAccounts" target="_blank" rel="noopener noreferrer" class="underline"
                            >Google Cloud console</a
                        >, enable the
                        <a :href="dataApi" target="_blank" rel="noopener noreferrer" class="underline"
                            >Analytics Data API</a
                        >, and add the account as a viewer of your GA4 property.</Text
                    >
                </div>

                <Input
                    v-model="form.google_analytics_property_id"
                    label="GA4 property ID"
                    placeholder="123456789"
                    description="In Google Analytics under Admin → Property details."
                    :error="form.errors.google_analytics_property_id"
                />

                <Textarea
                    v-model="form.google_analytics_credentials"
                    :rows="5"
                    label="Service account JSON"
                    :placeholder="state.hint !== '' ? state.hint : 'Paste the JSON key file…'"
                    :description="state.hint !== '' ? 'Leave blank to keep the saved key file.' : undefined"
                    :error="form.errors.google_analytics_credentials"
                />
            </div>

            <IntegrationActions
                v-if="canEdit"
                name="Google Analytics"
                effect="Your site stops sending visits to Google Analytics, and its reports disappear from the admin."
                :connected="state.connected"
                :test="
                    form.google_analytics_property_id !== ''
                        ? 'Runs a small report with the service account'
                        : undefined
                "
                :testing="testing"
                :saving="form.processing"
                @disconnect="disconnect"
                @test="test"
            />
        </form>
    </Modal>
</template>
