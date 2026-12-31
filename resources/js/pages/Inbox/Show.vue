<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import { Link as PageLink, router } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, ref } from 'vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { copyText } from '@/lib/copy';
import { modal } from '@/lib/modals';
import { useSending } from '@/lib/sending';
import { dismissToast, toast } from '@/lib/toast';
import { emailLink, phoneLink } from '@/lib/contact';
import { relativeTime } from '@/lib/time';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Card,
    Description,
    Heading,
    Link,
    Modal,
    ModalClose,
    ModalTrigger,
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
    replied_at: string | null;
    can_reply: boolean;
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
    details: { label: string; value: string; kind?: 'email' | 'phone' }[];
    newsletter: NewsletterStatus | null;
    newer: string | null;
    older: string | null;
    can: { delete: boolean };
}>();

const base = `/admin/inbox/${props.submission.id}`;

const QUOTE_LIMIT = 1500;

const reply = computed(() => {
    const { email, form_name, message, name, received } = props.submission;
    const about = props.details.find((detail) => detail.label.toLowerCase() === 'subject')?.value ?? form_name;
    const quoted = (message ?? '').slice(0, QUOTE_LIMIT).replace(/^/gm, '> ');
    const query = [
        `subject=${encodeURIComponent(`Re: ${about ?? 'your message'}`)}`,
        ...(message
            ? [
                  `body=${encodeURIComponent(`\n\n${name ?? email} wrote on ${received}:\n${quoted}`.replace(/\n/g, '\r\n'))}`,
              ]
            : []),
    ];

    return `mailto:${encodeURIComponent(email ?? '').replace('%40', '@')}?${query.join('&')}`;
});

function linkTo({ kind, value }: { kind?: 'email' | 'phone'; value: string }): string | undefined {
    if (kind === 'email') {
        return emailLink(value);
    }

    return kind === 'phone' ? phoneLink(value) : undefined;
}

const copied = ref(false);

async function copyEmail(): Promise<void> {
    if (!(await copyText(props.submission.email ?? ''))) {
        return;
    }

    copied.value = true;
    window.setTimeout(() => (copied.value = false), 1500);
}

const { sending, during } = useSending<'replied' | 'newsletter' | 'delete'>();

let offer: number | null = null;

function dismissOffer(): void {
    if (offer !== null) {
        dismissToast(offer);
        offer = null;
    }
}

function offerReplied(): void {
    if (!props.submission.can_reply || props.submission.replied_at) {
        return;
    }

    dismissOffer();
    offer = toast({
        text: 'Sent your reply?',
        duration: 0,
        action: { label: 'Mark as replied', run: toggleReplied },
    });
}

onBeforeUnmount(dismissOffer);

function toggleReplied(): void {
    dismissOffer();
    router.post(`${base}/replied`, {}, during('replied'));
}

function retry(): void {
    router.post(`${base}/newsletter`, {}, during('newsletter'));
}

function destroy(): void {
    router.delete(base, during('delete', { onFinish: () => modal('delete-submission').close() }));
}
</script>

<template>
    <AdminLayout :title="submission.name ?? 'Message'">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl('/admin/inbox')">Inbox</BreadcrumbsItem>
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
                        <Button v-if="newsletter.failed" size="sm" :loading="sending === 'newsletter'" @click="retry"
                            >Send again</Button
                        >
                    </div>

                    <p
                        v-if="submission.message"
                        class="mt-6 text-base leading-relaxed break-words whitespace-pre-line text-zinc-800 dark:text-white"
                        data-message
                    >
                        {{ submission.message }}
                    </p>

                    <dl
                        v-if="details.length > 0"
                        :class="[
                            'mt-6 grid gap-x-6 gap-y-2 text-sm sm:grid-cols-[8rem_1fr]',
                            submission.message && 'border-t border-zinc-200 pt-6 dark:border-white/10',
                        ]"
                    >
                        <template v-for="(detail, index) in details" :key="index">
                            <dt class="text-zinc-500 dark:text-zinc-300">{{ detail.label }}</dt>
                            <dd class="break-words text-zinc-700 dark:text-zinc-200">
                                <Link
                                    v-if="linkTo(detail)"
                                    class="relative inline-block touch-target-y"
                                    :href="linkTo(detail)"
                                    external
                                    >{{ detail.value }}</Link
                                >
                                <template v-else>{{ detail.value }}</template>
                            </dd>
                        </template>
                    </dl>
                </section>

                <Text size="sm" variant="subtle">
                    From IP {{ submission.ip ?? 'unknown' }}
                    <template v-if="submission.locale"> · {{ submission.locale }}</template>
                    <template v-if="submission.country"> · {{ submission.country }}</template>
                    <template v-if="submission.page">
                        ·
                        <PageLink
                            class="relative inline-block touch-target-y underline"
                            :href="`/admin/pages/${submission.page.id}/edit`"
                            >{{ submission.page.title ?? 'Untitled' }}</PageLink
                        >
                    </template>
                </Text>

                <nav v-if="newer || older" aria-label="Messages" class="flex gap-2" data-message-steps>
                    <Button v-if="newer" :href="newer" size="sm" icon="arrow-left">Newer</Button>
                    <Spacer />
                    <Button v-if="older" :href="older" size="sm" icon-trailing="arrow-right">Older</Button>
                </nav>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <div v-if="submission.email" class="flex gap-2">
                        <Button
                            :href="reply"
                            external
                            variant="primary"
                            icon="arrow-uturn-left"
                            class="min-w-0 flex-1"
                            @click="offerReplied"
                            >Reply</Button
                        >
                        <Button
                            variant="filled"
                            :icon="copied ? 'check' : 'clipboard-document'"
                            :tooltip="copied ? 'Copied' : 'Copy email address'"
                            class="shrink-0"
                            @click="copyEmail"
                        />
                    </div>
                    <Button
                        v-if="submission.can_reply"
                        :icon="submission.replied_at ? 'x-mark' : 'check'"
                        class="w-full"
                        :loading="sending === 'replied'"
                        @click="toggleReplied"
                        >{{ submission.replied_at ? 'Mark as not replied' : 'Mark as replied' }}</Button
                    >
                    <div class="grid grid-cols-2 gap-4">
                        <Button :href="listUrl('/admin/inbox')" variant="filled" icon="arrow-left">Back</Button>
                        <ModalTrigger v-if="can.delete" name="delete-submission">
                            <Button icon="trash" class="w-full text-red-600 dark:text-red-300">Delete</Button>
                        </ModalTrigger>
                    </div>
                    <Text v-if="submission.replied_at" size="sm"
                        >Marked as replied {{ relativeTime(submission.replied_at) }}</Text
                    >
                    <Text v-else-if="submission.read_at" size="sm">Read {{ relativeTime(submission.read_at) }}</Text>
                </Card>
            </div>
        </div>

        <Modal v-if="can.delete" name="delete-submission" heading="Delete message">
            <Text>Are you sure you want to delete this message? This cannot be undone.</Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" :loading="sending === 'delete'" @click="destroy">Delete</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
