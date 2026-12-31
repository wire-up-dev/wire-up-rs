<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { ref } from 'vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Input,
    Pillbox,
    PillboxOption,
    Select,
    SelectOption,
    Separator,
    Switch,
} from '@/components/ui';

interface GeneralForm {
    languages: string[];
    home_page_id: number | null;
    contact_email: string;
    currency: string;
    allow_registration: boolean;
    require_two_factor: boolean;
    page_cache: boolean;
}

const props = defineProps<{
    form: GeneralForm;
    locales: { code: string; label: string }[];
    pages: { id: number; title: string }[];
    currencies: { code: string; label: string }[];
    can_edit: boolean;
}>();

const form = useForm<GeneralForm>({ ...props.form, languages: [...props.form.languages] });
clearErrorsOnChange(form, () => form.data());
const clearing = ref(false);

warnWhenDirty(() => form.isDirty && !form.processing);

function update(): void {
    form.put('/admin/settings/general', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}

function clearPageCache(): void {
    router.delete('/admin/settings/page-cache', {
        preserveScroll: true,
        preserveState: true,
        onStart: () => (clearing.value = true),
        onFinish: () => (clearing.value = false),
    });
}
</script>

<template>
    <AdminLayout title="General">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>General</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" novalidate @submit.prevent="update">
            <div class="space-y-10 md:col-span-3">
                <Select
                    v-model="form.home_page_id"
                    variant="listbox"
                    searchable
                    label="Homepage"
                    placeholder="Select a page…"
                    description="The page shown at your site’s root. Visiting its own URL redirects there."
                    :error="form.errors.home_page_id"
                >
                    <SelectOption v-for="page in pages" :key="page.id" :value="page.id" :label="page.title" />
                </Select>

                <Input
                    v-model="form.contact_email"
                    type="email"
                    label="Communication email"
                    placeholder="you@example.com"
                    description="Where system notifications and form submissions without a recipient of their own are sent."
                    :error="form.errors.contact_email"
                />

                <Separator />

                <Pillbox
                    v-model="form.languages"
                    label="Languages"
                    placeholder="Select languages…"
                    description="Pick the languages your site supports. The default language is always kept active."
                    :error="form.errors.languages"
                >
                    <PillboxOption
                        v-for="option in locales"
                        :key="option.code"
                        :value="option.code"
                        :label="option.label"
                    />
                </Pillbox>

                <Select
                    v-model="form.currency"
                    variant="listbox"
                    searchable
                    label="Currency"
                    placeholder="Select a currency…"
                    description="Used to format money fields across your site."
                    :error="form.errors.currency"
                >
                    <SelectOption
                        v-for="currency in currencies"
                        :key="currency.code"
                        :value="currency.code"
                        :label="currency.label"
                    />
                </Select>

                <Separator />

                <Switch
                    v-model="form.allow_registration"
                    align="left"
                    label="Allow sign-ups"
                    description="Let visitors create their own accounts. When off, the registration page is unavailable."
                />

                <Switch
                    v-model="form.require_two_factor"
                    align="left"
                    label="Require two-factor authentication for staff"
                    description="Anyone with admin access must use an authenticator app or sign in with a passkey before they can use the admin panel."
                />

                <Separator />

                <div class="space-y-3">
                    <Switch
                        v-model="form.page_cache"
                        align="left"
                        label="Speed up pages for visitors"
                        description="Keeps a ready-made copy of each page for visitors who are not signed in. Copies refresh by themselves whenever you change content or settings."
                    />
                    <Button v-if="can_edit" size="sm" icon="arrow-path" :loading="clearing" @click="clearPageCache"
                        >Clear saved copies</Button
                    >
                </div>

                <SaveBar v-if="can_edit" sticky :loading="form.processing" />
            </div>
        </form>
    </AdminLayout>
</template>
