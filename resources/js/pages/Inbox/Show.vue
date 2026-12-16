<script setup lang="ts">
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import { router } from '@inertiajs/vue3';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { modal } from '@/lib/modals';
import { relativeTime } from '@/lib/time';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Card,
    Description,
    Heading,
    Modal,
    ModalClose,
    ModalTrigger,
    Separator,
    Spacer,
    Text,
} from '@/components/ui';
import type { BadgeColor } from '@/components/ui/Badge.vue';
import type { IconName } from '@/components/ui';

interface Submission {
    id: number;
    name: string | null;
    email: string | null;
    form_name: string | null;
    message: string | null;
    ip: string | null;
    locale: string | null;
    country: string | null;
    page: { id: number; title: string | null } | null;
    received: string;
    read_at: string | null;
}

interface NewsletterStatus {
    color: BadgeColor;
    icon: IconName;
    label: string;
    error: string;
    failed: boolean;
}

const props = defineProps<{
    submission: Submission;
    details: { label: string; value: string }[];
    newsletter: NewsletterStatus | null;
    can: { delete: boolean };
}>();

const base = `/admin/inbox/${props.submission.id}`;

function retry(): void {
    router.post(`${base}/newsletter`, {}, { preserveScroll: true });
}

function destroy(): void {
    router.delete(base, { onFinish: () => modal('delete-submission').close() });
}
</script>

<template>
    <AdminLayout :title="submission.name ?? 'Message'">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/inbox">Inbox</BreadcrumbsItem>
                <BreadcrumbsItem>{{ submission.name ?? 'Message' }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="submission.name ?? 'Message'" :parent="{ label: 'Inbox', href: '/admin/inbox' }" />
        </template>

        <div class="grid items-stretch gap-10 md:grid-cols-5">
            <div class="grid max-w-5xl content-start gap-6 md:col-span-3">
                <section class="grid gap-2 pb-6">
                    <div class="flex items-center justify-between gap-3">
                        <Heading :level="2">{{ submission.name ?? 'Unknown sender' }}</Heading>
                        <Badge v-if="submission.form_name" size="sm">{{ submission.form_name }}</Badge>
                    </div>
                    <Description>Received {{ submission.received }}</Description>

                    <div v-if="newsletter" class="mt-4 flex items-start justify-between gap-4" data-newsletter-status>
                        <div class="grid gap-2 justify-items-start">
                            <Badge size="sm" :color="newsletter.color" :icon="newsletter.icon">{{
                                newsletter.label
                            }}</Badge>
                            <Text v-if="newsletter.error !== ''" size="sm">{{ newsletter.error }}</Text>
                        </div>
                        <Button v-if="newsletter.failed" size="sm" @click="retry">Send again</Button>
                    </div>

                    <dl v-if="details.length > 0" class="mt-6 grid gap-x-6 gap-y-4 sm:grid-cols-[8rem_1fr]">
                        <template v-for="(detail, index) in details" :key="index">
                            <dt class="text-sm font-medium text-zinc-500 dark:text-zinc-400">{{ detail.label }}</dt>
                            <dd class="break-words text-zinc-800 dark:text-white">{{ detail.value }}</dd>
                        </template>
                    </dl>
                </section>

                <template v-if="submission.message">
                    <Separator />
                    <section class="grid gap-2">
                        <Heading :level="2">Message</Heading>
                        <Text class="mt-4 leading-relaxed whitespace-pre-line">{{ submission.message }}</Text>
                    </section>
                </template>

                <Text size="sm" variant="subtle">
                    From IP {{ submission.ip ?? 'unknown' }}
                    <template v-if="submission.locale"> · {{ submission.locale }}</template>
                    <template v-if="submission.country"> · {{ submission.country }}</template>
                    <template v-if="submission.page">
                        ·
                        <a class="underline" :href="`/admin/pages/${submission.page.id}/edit`">{{
                            submission.page.title ?? 'Untitled'
                        }}</a>
                    </template>
                </Text>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0">
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <Button
                        v-if="submission.email"
                        :href="`mailto:${submission.email}`"
                        external
                        variant="primary"
                        icon="arrow-uturn-left"
                        class="w-full"
                        >Reply</Button
                    >
                    <div class="grid grid-cols-2 gap-4">
                        <Button href="/admin/inbox" variant="filled" icon="arrow-left">Back</Button>
                        <ModalTrigger v-if="can.delete" name="delete-submission">
                            <Button variant="danger" icon="trash" class="w-full">Delete</Button>
                        </ModalTrigger>
                    </div>
                    <Text v-if="submission.read_at" size="sm">Read {{ relativeTime(submission.read_at) }}</Text>
                </Card>
            </div>
        </div>

        <Modal v-if="can.delete" name="delete-submission" heading="Delete message" class="min-w-88">
            <Text>Are you sure you want to delete this message? This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="destroy">Delete</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
