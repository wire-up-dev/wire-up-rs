<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { Breadcrumbs, BreadcrumbsItem, Button, Input, Radio, RadioGroup } from '@/components/ui';

interface SocialForm {
    links: Record<string, string>;
    variant: string;
}

const props = defineProps<{
    form: SocialForm;
    platforms: { key: string; label: string; placeholder: string }[];
    variants: { value: string; label: string }[];
    can_edit: boolean;
}>();

const form = useForm<SocialForm>(JSON.parse(JSON.stringify(props.form)));

warnWhenDirty(() => form.isDirty && !form.processing);

function update(): void {
    form.put('/admin/settings/social', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}
</script>

<template>
    <AdminLayout title="Social">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Social</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" @submit.prevent="update">
            <div class="space-y-10 md:col-span-3">
                <div class="grid gap-6 sm:grid-cols-2">
                    <Input
                        v-for="platform in platforms"
                        :key="platform.key"
                        v-model="form.links[platform.key]"
                        type="url"
                        openable
                        :label="platform.label"
                        :placeholder="platform.placeholder"
                        :error="form.errors[`links.${platform.key}` as keyof SocialForm]"
                    />
                </div>

                <RadioGroup
                    v-model="form.variant"
                    variant="segmented"
                    label="Icon style"
                    description="How the social icons render in your footer."
                    :error="form.errors.variant"
                >
                    <Radio v-for="option in variants" :key="option.value" :value="option.value" :label="option.label" />
                </RadioGroup>

                <div v-if="can_edit">
                    <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
                </div>
            </div>
        </form>
    </AdminLayout>
</template>
