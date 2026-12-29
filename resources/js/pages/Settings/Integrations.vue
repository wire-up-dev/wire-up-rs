<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import GoogleAnalyticsIntegration from '@/components/admin/integrations/GoogleAnalyticsIntegration.vue';
import KeyIntegration from '@/components/admin/integrations/KeyIntegration.vue';
import MailIntegration from '@/components/admin/integrations/MailIntegration.vue';
import NewsletterIntegration from '@/components/admin/integrations/NewsletterIntegration.vue';
import SlackIntegration from '@/components/admin/integrations/SlackIntegration.vue';
import StripeIntegration from '@/components/admin/integrations/StripeIntegration.vue';
import TurnstileIntegration from '@/components/admin/integrations/TurnstileIntegration.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Heading,
    Modal,
    ModalClose,
    Separator,
    Text,
    Textarea,
} from '@/components/ui';

const props = defineProps<{
    mail: InstanceType<typeof MailIntegration>['$props']['mail'];
    cards: {
        stripe: InstanceType<typeof StripeIntegration>['$props']['state'];
        pexels: { connected: boolean; hint: string };
        google_analytics: InstanceType<typeof GoogleAnalyticsIntegration>['$props']['state'];
        google_maps: { connected: boolean; hint: string };
        slack: InstanceType<typeof SlackIntegration>['$props']['state'];
        turnstile: InstanceType<typeof TurnstileIntegration>['$props']['state'];
        newsletter: InstanceType<typeof NewsletterIntegration>['$props']['state'];
        custom_code: { head_scripts: string; body_scripts: string };
    };
    can_edit: boolean;
}>();

const placeholder = ['<script>…</', 'script>'].join('');
const code = useForm({ ...props.cards.custom_code });

warnWhenDirty(() => code.isDirty && !code.processing);

function updateCode(): void {
    code.put('/admin/settings/custom-code', {
        preserveScroll: true,
        onSuccess: () => code.defaults(),
    });
}
</script>

<template>
    <AdminLayout title="Integrations">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Integrations</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="space-y-10">
            <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
                <StripeIntegration :state="cards.stripe" :can-edit="can_edit" />
                <KeyIntegration
                    integration="pexels"
                    name="Pexels"
                    description="Search and import free photos and videos in the media library."
                    heading="Connect Pexels"
                    intro="Enables searching and importing photos and videos from Pexels in the media library. Create a free key at pexels.com/api."
                    label="Pexels API key"
                    placeholder="Paste your Pexels API key…"
                    effect="You can’t search Pexels in the media library. Photos and videos you already imported stay."
                    :state="cards.pexels"
                    :can-edit="can_edit"
                >
                    <template #logo>
                        <svg viewBox="0 0 32 32" class="size-7" xmlns="http://www.w3.org/2000/svg">
                            <rect width="32" height="32" rx="6" fill="#05A081" />
                            <path
                                fill="#fff"
                                d="M12.6 8.8h4.6c3 0 5.1 2 5.1 4.9s-2.1 4.9-5.1 4.9h-2.1v4.6h-2.5V8.8Zm2.5 2.3v5.2h1.9c1.6 0 2.7-1 2.7-2.6s-1.1-2.6-2.7-2.6h-1.9Z"
                            />
                        </svg>
                    </template>
                </KeyIntegration>
                <GoogleAnalyticsIntegration :state="cards.google_analytics" :can-edit="can_edit" />
                <KeyIntegration
                    integration="google-maps"
                    name="Google Maps"
                    description="Use the official Maps Embed API for location blocks."
                    heading="Connect Google Maps"
                    intro="Uses the Google Maps Embed API for location blocks. Enable the Maps Embed API and create a key in the Google Cloud console."
                    label="Google Maps API key"
                    placeholder="Paste your Google Maps API key…"
                    effect="Location blocks go back to the basic Google map."
                    :state="cards.google_maps"
                    :can-edit="can_edit"
                >
                    <template #logo>
                        <svg viewBox="0 0 24 24" class="size-7" xmlns="http://www.w3.org/2000/svg">
                            <path
                                fill="#EA4335"
                                d="M12 2c-3.9 0-7 3.1-7 7 0 4.9 7 13 7 13s7-8.1 7-13c0-3.9-3.1-7-7-7z"
                            />
                            <circle cx="12" cy="9" r="2.6" fill="#fff" />
                        </svg>
                    </template>
                </KeyIntegration>
                <SlackIntegration :state="cards.slack" :can-edit="can_edit" />
                <TurnstileIntegration :state="cards.turnstile" :can-edit="can_edit" />
                <NewsletterIntegration :state="cards.newsletter" :can-edit="can_edit" />
                <MailIntegration :mail="mail" :can-edit="can_edit" />
            </div>

            <Separator variant="subtle" />

            <form class="max-w-3xl space-y-6" @submit.prevent="updateCode">
                <div class="space-y-3">
                    <Heading :level="2">Custom code</Heading>
                    <Text
                        >Paste tracking pixels, analytics or other third-party snippets. Code is added as-is to every
                        page on your public site, so only add code from sources you trust.</Text
                    >
                    <div class="flex flex-wrap items-center gap-3">
                        <Button icon="code-bracket" variant="filled" @click="modal('site-head-scripts').show()">{{
                            code.head_scripts !== '' ? 'Edit head code' : 'Add head code'
                        }}</Button>
                        <Button icon="code-bracket" variant="filled" @click="modal('site-body-scripts').show()">{{
                            code.body_scripts !== '' ? 'Edit body code' : 'Add body code'
                        }}</Button>
                    </div>
                    <Text
                        v-if="code.errors.head_scripts || code.errors.body_scripts"
                        class="text-red-700 dark:text-red-300"
                        >{{ code.errors.head_scripts ?? code.errors.body_scripts }}</Text
                    >
                </div>

                <Modal name="site-head-scripts" heading="Custom head code" class="w-full md:max-w-2xl">
                    <div class="space-y-6">
                        <Text
                            >Added inside the &lt;head&gt; tag on every page. Use for Facebook Pixel, BugHerd,
                            verification tags and similar snippets.</Text
                        >
                        <Textarea
                            v-model="code.head_scripts"
                            :rows="12"
                            class="font-mono text-sm"
                            :placeholder="placeholder"
                        />
                        <div class="flex justify-end">
                            <ModalClose>
                                <Button variant="primary">Done</Button>
                            </ModalClose>
                        </div>
                    </div>
                </Modal>

                <Modal name="site-body-scripts" heading="Custom body code" class="w-full md:max-w-2xl">
                    <div class="space-y-6">
                        <Text
                            >Added just before the closing &lt;/body&gt; tag on every page. Use for chat widgets and
                            scripts that should load last.</Text
                        >
                        <Textarea
                            v-model="code.body_scripts"
                            :rows="12"
                            class="font-mono text-sm"
                            :placeholder="placeholder"
                        />
                        <div class="flex justify-end">
                            <ModalClose>
                                <Button variant="primary">Done</Button>
                            </ModalClose>
                        </div>
                    </div>
                </Modal>

                <SaveBar v-if="can_edit" :loading="code.processing" />
            </form>
        </div>
    </AdminLayout>
</template>
