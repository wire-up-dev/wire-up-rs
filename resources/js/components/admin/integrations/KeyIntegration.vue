<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import IntegrationCard from '@/components/admin/IntegrationCard.vue';
import UnreadableNotice from '@/components/admin/integrations/UnreadableNotice.vue';
import IntegrationActions from '@/components/admin/integrations/IntegrationActions.vue';
import { useIntegration } from '@/components/admin/integrations/connect';
import { Heading, Input, Modal, Text } from '@/components/ui';

const props = defineProps<{
    integration: string;
    name: string;
    description: string;
    heading: string;
    intro: string;
    label: string;
    placeholder: string;
    effect: string;
    state: { connected: boolean; hint: string };
    canEdit: boolean;
}>();

const form = useForm({ key: '' });
const { open, unreadable, save, disconnect } = useIntegration(props.integration, form, ['key']);
</script>

<template>
    <IntegrationCard
        :name="name"
        :description="description"
        :connected="state.connected"
        :unreadable="unreadable"
        @open="open = true"
    >
        <template #logo>
            <slot name="logo" />
        </template>
    </IntegrationCard>

    <Modal :label="state.connected ? name : heading" v-model:open="open" class="w-full md:max-w-lg">
        <form class="space-y-6" @submit.prevent="save">
            <div>
                <Heading size="lg">{{ state.connected ? name : heading }}</Heading>
                <Text class="mt-2">{{ intro }}</Text>
            </div>

            <UnreadableNotice v-if="unreadable" />

            <Input
                v-model="form.key"
                type="password"
                viewable
                :label="label"
                :placeholder="state.connected ? state.hint : placeholder"
                :description="state.connected ? 'Leave blank to keep the saved key.' : undefined"
                :error="form.errors.key"
            />

            <IntegrationActions
                v-if="canEdit"
                :name="name"
                :effect="effect"
                :connected="state.connected"
                :saving="form.processing"
                @disconnect="disconnect"
            />
        </form>
    </Modal>
</template>
