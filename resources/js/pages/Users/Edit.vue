<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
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
    Select,
    SelectOption,
    Separator,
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
    roles: { id: number; name: string }[];
    lock_reason: string | null;
    is_self: boolean;
    can_impersonate: boolean;
}>();

const form = useForm({
    name: props.user.name,
    email: props.user.email,
    role_id: props.user.role_id,
    active: props.user.active,
    remove_photo: false,
    password: '',
    password_confirmation: '',
});

warnWhenDirty(() => form.isDirty && !form.processing);

const roleName = computed(() => props.roles.find((role) => role.id === form.role_id)?.name);

const lastSeen = computed(() => {
    if (!props.user.last_seen_at) {
        return 'Never';
    }

    const seconds = Math.round((Date.now() - new Date(props.user.last_seen_at).getTime()) / 1000);
    const units: [Intl.RelativeTimeFormatUnit, number][] = [
        ['year', 31_536_000],
        ['month', 2_592_000],
        ['week', 604_800],
        ['day', 86_400],
        ['hour', 3_600],
        ['minute', 60],
    ];
    const format = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' });

    for (const [unit, size] of units) {
        if (Math.abs(seconds) >= size) {
            return format.format(-Math.round(seconds / size), unit);
        }
    }

    return format.format(-seconds, 'second');
});

function update(): void {
    form.put(`/admin/users/${props.user.id}`, {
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

function impersonate(): void {
    router.post(`/admin/users/${props.user.id}/impersonate`);
}
</script>

<template>
    <AdminLayout :title="`Edit ${user.name}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/users">Users</BreadcrumbsItem>
                <BreadcrumbsItem>{{ user.name }}</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <form class="grid items-stretch gap-10 md:grid-cols-5" @submit.prevent="update">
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
                        <Input v-model="form.name" label="Full name" :error="form.errors.name" />
                        <Input v-model="form.email" type="email" label="Email" :error="form.errors.email" />
                    </div>
                </fieldset>

                <Separator />

                <fieldset class="grid gap-2">
                    <Heading :level="2">Change password</Heading>
                    <Description>Ensure the account is using a long, random password to stay secure.</Description>

                    <div class="mt-4 grid gap-6 md:grid-cols-2">
                        <Input
                            v-model="form.password"
                            type="password"
                            viewable
                            label="Password"
                            :error="form.errors.password"
                        />
                        <Input v-model="form.password_confirmation" type="password" viewable label="Confirm Password" />
                    </div>
                </fieldset>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0">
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
                                    <Text>{{ roleName }}</Text>
                                </div>
                            </AccordionHeading>
                            <AccordionContent class="mt-3">
                                <Select
                                    v-model="form.role_id"
                                    variant="listbox"
                                    :disabled="is_self"
                                    :description="is_self ? 'You cannot change your own role.' : undefined"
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
                        <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
                        <Button href="/admin/users" icon="arrow-left">Back</Button>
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
    </AdminLayout>
</template>
