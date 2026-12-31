<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Description,
    FieldError,
    Heading,
    Input,
    Label,
    Text,
} from '@/components/ui';

const props = defineProps<{
    email: string;
    slack_hint: string;
    email_placeholder: string;
}>();

const base = '/admin/settings/developer';
const slackPlaceholder = 'https://hooks.slack.com/services/…';
const form = useForm({
    error_report_email: props.email,
    error_report_slack_webhook_url: '',
});
clearErrorsOnChange(form, () => form.data());

warnWhenDirty(() => form.isDirty && !form.processing);

function update(): void {
    form.put(base, {
        preserveScroll: true,
        onSuccess: () => {
            form.defaults({ error_report_email: form.error_report_email, error_report_slack_webhook_url: '' });
            form.reset();
        },
    });
}

function removeSlack(): void {
    router.delete(`${base}/slack`, { preserveScroll: true });
}

function sendTest(): void {
    router.post(`${base}/test`, {}, { preserveScroll: true });
}
</script>

<template>
    <AdminLayout title="Developer">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Developer</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="max-w-xl space-y-6" novalidate @submit.prevent="update">
            <div>
                <Heading size="lg" :level="2">Error reports</Heading>
                <Text class="mt-2"
                    >Get an email or a Slack message when something goes wrong on this site. Each error is sent at most
                    once an hour.</Text
                >
            </div>

            <Input
                v-model="form.error_report_email"
                type="email"
                label="Email"
                :placeholder="email_placeholder"
                :error="form.errors.error_report_email"
            />

            <div class="grid gap-2">
                <Label>Slack webhook URL</Label>
                <Description v-if="slack_hint !== ''">Leave blank to keep the saved webhook.</Description>
                <div class="flex items-center gap-2">
                    <Input
                        v-model="form.error_report_slack_webhook_url"
                        type="password"
                        viewable
                        class="flex-1"
                        aria-label="Slack webhook URL"
                        :placeholder="slack_hint !== '' ? slack_hint : slackPlaceholder"
                    />
                    <Button v-if="slack_hint !== ''" type="button" @click="removeSlack">Remove</Button>
                </div>
                <FieldError :message="form.errors.error_report_slack_webhook_url" />
            </div>

            <SaveBar :loading="form.processing">
                <Button type="button" @click="sendTest">Send a test report</Button>
            </SaveBar>
        </form>
    </AdminLayout>
</template>
