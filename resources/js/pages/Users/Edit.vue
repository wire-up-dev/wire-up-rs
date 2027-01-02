<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import { router, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';
import { relativeTime } from '@/lib/time';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
    Avatar,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Card,
    Description,
    FieldError,
    Heading,
    Input,
    Label,
    Modal,
    ModalClose,
    Select,
    SelectOption,
    Separator,
    Spacer,
    Switch,
    Text,
} from '@/components/ui';

const props = defineProps<{
    user: {
        id: number;
        name: string;
        email: string;
        photo_url: string | null;
        role_id: number | null;
        active: boolean;
        invited_on: string | null;
        invite_pending: boolean;
        last_seen_at: string | null;
    };
    roles: { id: number; name: string; access: string }[];
    lock_reason: string | null;
    is_self: boolean;
    two_factor_on: boolean;
    can_impersonate: boolean;
}>();

const form = useForm('put', () => `/admin/users/${props.user.id}`, {
    name: props.user.name,
    email: props.user.email,
    role_id: props.user.role_id,
    active: props.user.active,
    remove_photo: false,
    password: '',
    password_confirmation: '',
});
clearErrorsOnChange(form, () => form.data());

warnWhenDirty(() => form.isDirty && !form.processing);

const chosenRole = computed(() => props.roles.find((role) => role.id === form.role_id));

const lastSeen = computed(() => (props.user.last_seen_at ? relativeTime(props.user.last_seen_at) : 'Never'));

function checkPassword(): void {
    if (form.password && form.password_confirmation) {
        form.validate('password');
    }
}

function update(): void {
    form.submit({
        preserveScroll: true,
        onSuccess: () => {
            form.reset('password', 'password_confirmation');
            form.defaults();
        },
    });
}

function sendInvitation(): void {
    router.post(`/admin/users/${props.user.id}/invitation`, {}, { preserveScroll: true });
}

const turningOff = useForm({});

function turnOffTwoFactor(): void {
    turningOff.post(`/admin/users/${props.user.id}/two-factor/disable`, {
        preserveScroll: true,
        onSuccess: () => modal('turn-off-two-factor').close(),
    });
}

function impersonate(): void {
    router.post(`/admin/users/${props.user.id}/impersonate`);
}
</script>

<template>
    <AdminLayout :title="`Edit ${user.name}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl('/admin/users')">Users</BreadcrumbsItem>
                <BreadcrumbsItem>{{ user.name }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="user.name" :parent="{ label: 'Users', href: '/admin/users' }" />
        </template>

        <form class="grid items-stretch gap-10 md:grid-cols-5" novalidate @submit.prevent="update">
            <div class="grid max-w-5xl content-start gap-6 md:col-span-3">
                <Callout
                    v-if="user.invite_pending"
                    :variant="user.invited_on ? 'secondary' : 'warning'"
                    :icon="user.invited_on ? 'envelope' : 'exclamation-triangle'"
                    :text="
                        user.invited_on
                            ? `Invitation sent on ${user.invited_on}. This user has not signed in yet.`
                            : 'No invitation has reached this user yet, and they have never signed in.'
                    "
                >
                    <template #actions>
                        <Button size="sm" type="button" @click="sendInvitation">
                            {{ user.invited_on ? 'Resend invitation' : 'Send invitation' }}
                        </Button>
                    </template>
                </Callout>

                <fieldset class="grid gap-2 pb-6">
                    <Heading :level="2">Account</Heading>
                    <Description>Update the user's name and email associated with this account.</Description>

                    <div class="mt-4 grid gap-6 md:grid-cols-2">
                        <div v-if="user.photo_url && !form.remove_photo" class="flex items-center gap-3 md:col-span-2">
                            <Avatar size="xl" :src="user.photo_url" :name="user.name" />
                            <div class="flex flex-col gap-3">
                                <Label>Profile photo</Label>
                                <Button type="button" size="sm" variant="filled" @click="form.remove_photo = true"
                                    >Delete</Button
                                >
                            </div>
                        </div>
                        <Input
                            v-model="form.name"
                            label="Full name"
                            :error="form.errors.name"
                            @blur="form.validate('name')"
                        />
                        <Input
                            v-model="form.email"
                            type="email"
                            label="Email"
                            :error="form.errors.email"
                            @blur="form.validate('email')"
                        />
                    </div>
                </fieldset>

                <Separator />

                <fieldset class="grid gap-2 pb-6">
                    <Heading :level="2">Change password</Heading>
                    <Description>Ensure the account is using a long, random password to stay secure.</Description>

                    <div class="mt-4 grid gap-6 md:grid-cols-2">
                        <Input
                            v-model="form.password"
                            type="password"
                            viewable
                            label="Password"
                            :error="form.errors.password"
                            @blur="checkPassword"
                        />
                        <Input
                            v-model="form.password_confirmation"
                            type="password"
                            viewable
                            label="Confirm password"
                            @blur="checkPassword"
                        />
                    </div>
                </fieldset>

                <template v-if="two_factor_on">
                    <Separator />

                    <section class="grid justify-items-start gap-2">
                        <Heading :level="2">Two-factor authentication</Heading>
                        <Description>Turn it off if this user can’t get codes anymore.</Description>
                        <Button type="button" icon="lock-open" class="mt-4" @click="modal('turn-off-two-factor').show()"
                            >Turn off two-factor</Button
                        >
                    </section>
                </template>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <Accordion>
                        <AccordionItem>
                            <AccordionHeading>
                                <div class="flex flex-1 items-center justify-between">
                                    Allow login
                                    <Text
                                        :class="
                                            form.active
                                                ? 'text-green-600 dark:text-green-400'
                                                : 'text-red-500 dark:text-red-400'
                                        "
                                        >{{ form.active ? 'Yes' : 'No' }}</Text
                                    >
                                </div>
                            </AccordionHeading>
                            <AccordionContent class="mt-3">
                                <Switch
                                    v-model="form.active"
                                    label="Allow this user to sign in"
                                    :disabled="lock_reason !== null"
                                    :description="lock_reason ?? undefined"
                                    align="left"
                                />
                                <FieldError :message="form.errors.active" />
                            </AccordionContent>
                        </AccordionItem>

                        <AccordionItem>
                            <AccordionHeading>
                                <div class="flex flex-1 items-center justify-between">
                                    Role
                                    <Text>{{ chosenRole?.name }}</Text>
                                </div>
                            </AccordionHeading>
                            <AccordionContent class="mt-3">
                                <Select
                                    v-model="form.role_id"
                                    variant="listbox"
                                    aria-label="Role"
                                    :disabled="is_self"
                                    :description="is_self ? 'You cannot change your own role.' : chosenRole?.access"
                                    :error="form.errors.role_id"
                                >
                                    <SelectOption v-for="role in roles" :key="role.id" :value="role.id">{{
                                        role.name
                                    }}</SelectOption>
                                </Select>
                            </AccordionContent>
                        </AccordionItem>
                    </Accordion>

                    <div class="grid grid-cols-2 gap-4">
                        <Button type="submit" variant="primary" icon="check" :loading="form.processing" data-save
                            >Save</Button
                        >
                        <Button :href="listUrl('/admin/users')" variant="filled" icon="arrow-left">Back</Button>
                    </div>

                    <Button
                        v-if="can_impersonate"
                        type="button"
                        icon="arrow-right-end-on-rectangle"
                        class="w-full"
                        @click="impersonate"
                        >Log in as {{ user.name }}</Button
                    >

                    <Text size="sm">Last login {{ lastSeen }}</Text>
                </Card>
            </div>
        </form>

        <Modal label="Turn off two-factor authentication?" name="turn-off-two-factor">
            <form class="space-y-6" @submit.prevent="turnOffTwoFactor">
                <div>
                    <Heading size="lg">Turn off two-factor authentication?</Heading>
                    <Text class="mt-2">
                        {{ user.name }} will sign in without a code until they set it up again. Make sure the request
                        really came from them.
                    </Text>
                </div>
                <div class="flex gap-3">
                    <Spacer />
                    <ModalClose>
                        <Button variant="ghost" type="button">Cancel</Button>
                    </ModalClose>
                    <Button type="submit" variant="danger" :loading="turningOff.processing">Turn off</Button>
                </div>
            </form>
        </Modal>
    </AdminLayout>
</template>
