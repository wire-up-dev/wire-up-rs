<script setup lang="ts">
import { listUrl } from '@/lib/lists';
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import BreadcrumbsMenu from '@/components/admin/BreadcrumbsMenu.vue';
import TranslatedField from '@/components/admin/TranslatedField.vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { relativeTime } from '@/lib/time';
import { Breadcrumbs, BreadcrumbsItem, Button, Card, Description, Heading, Input, Text } from '@/components/ui';

const props = defineProps<{
    category: { id: number; name: string; updated_at: string };
    names: Record<string, string>;
    locale: string;
    locales: { code: string; name: string }[];
}>();

const locale = ref(props.locale);
const multiLocale = computed(() => props.locales.length > 1);

function switchLocale(): void {
    const codes = props.locales.map((option) => option.code);
    const index = codes.indexOf(locale.value);

    locale.value = codes[(index + 1) % codes.length] ?? locale.value;
}

const form = useForm({ name: { ...props.names } });
clearErrorsOnChange(form, () => form.data());

warnWhenDirty(() => form.isDirty && !form.processing);

function update(): void {
    form.put(`/admin/categories/${props.category.id}`, {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}

const title = computed(() => (props.category.name !== '' ? props.category.name : 'Untitled'));
const lastEdited = computed(() => relativeTime(props.category.updated_at));
</script>

<template>
    <AdminLayout :title="`Edit ${title}`">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem :href="listUrl('/admin/categories')">Categories</BreadcrumbsItem>
                <BreadcrumbsItem>{{ title }}</BreadcrumbsItem>
            </Breadcrumbs>
            <BreadcrumbsMenu :title="title" :parent="{ label: 'Categories', href: '/admin/categories' }" />
        </template>

        <form class="grid grid-cols-1 items-stretch gap-10 md:grid-cols-5" @submit.prevent="update">
            <div class="grid min-w-0 content-start gap-6 md:col-span-3">
                <fieldset class="grid gap-2 pb-6">
                    <Heading :level="2">Category</Heading>
                    <Description>The name shown wherever this category is used.</Description>

                    <div class="mt-4 md:w-1/2">
                        <TranslatedField
                            label="Name"
                            :locale="locale"
                            :multi-locale="multiLocale"
                            :error="form.errors[`name.${locale}` as keyof typeof form.errors]"
                            :texts="form.name"
                            @switch-locale="switchLocale"
                        >
                            <Input :key="`name-${locale}`" v-model="form.name[locale]" />
                        </TranslatedField>
                    </div>
                </fieldset>
            </div>

            <div class="mb-10 md:col-span-2 md:mb-0" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <div class="grid grid-cols-2 gap-4">
                        <Button type="submit" variant="primary" icon="check" :loading="form.processing" data-save
                            >Save</Button
                        >
                        <Button :href="listUrl('/admin/categories')" variant="filled" icon="arrow-left">Back</Button>
                    </div>

                    <Text size="sm">Last edited {{ lastEdited }}</Text>
                </Card>
            </div>
        </form>
    </AdminLayout>
</template>
