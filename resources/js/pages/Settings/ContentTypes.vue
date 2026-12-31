<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { VueDraggable } from 'vue-draggable-plus';
import { computed, reactive, ref, watch } from 'vue';
import ReorderHandle from '@/components/admin/ReorderHandle.vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';
import { toast } from '@/lib/toast';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Dropdown,
    Heading,
    Icon,
    Input,
    Label,
    Menu,
    MenuGroup,
    MenuItem,
    MenuSeparator,
    Modal,
    ModalClose,
    Select,
    SelectOption,
    Switch,
    Text,
    Textarea,
} from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

interface FieldDraft {
    _key: string;
    key: string;
    type: string;
    label: string;
    required: boolean;
    translatable: boolean;
    column: boolean;
    sortable: boolean;
    searchable: boolean;
    filterable: boolean;
    help: string;
    options: string;
    prefills: 'title' | 'description' | null;
    record_type: string;
    multiple: boolean;
    placement: string;
}

interface TypeDraft {
    _key: string;
    id: number | null;
    key: string;
    name: string;
    translations: Record<string, string>;
    slug_prefix: string;
    icon: string;
    breadcrumbs: boolean;
    has_detail_page: boolean;
    has_index_page: boolean;
    sellable: boolean;
    bookable: boolean;
    admin_only: boolean;
    fields: FieldDraft[];
    record_count: number;
    feed_url: string | null;
    linked_from: string[];
}

type StoredField = Omit<FieldDraft, '_key' | 'open'>;
type StoredType = Omit<TypeDraft, '_key' | 'open' | 'fields'> & { fields: StoredField[] };

interface Preset {
    key: string;
    name: string;
    slug_prefix: string;
    icon: string;
    sellable: boolean;
    fields: StoredField[];
}

interface FieldTypeOption {
    value: string;
    label: string;
    group: string;
    icon: string;
    translatable: boolean;
    can_translate: boolean;
    placement: string;
    options: boolean;
    filterable: boolean;
    list: boolean;
}

const props = defineProps<{
    types: StoredType[];
    presets: Preset[];
    sellable_fields: StoredField[];
    bookable_fields: StoredField[];
    field_types: FieldTypeOption[];
    placements: { value: string; label: string }[];
    extra_locales: { code: string; name: string }[];
    can_edit: boolean;
}>();

let sequence = 0;
const nextKey = (): string => String(sequence++);

const opened = reactive(new Set<string>());

function toggle(key: string): void {
    if (!opened.delete(key)) {
        opened.add(key);
    }
}

const draftField = (field: StoredField): FieldDraft => ({ ...field, _key: nextKey() });

const draftType = (type: StoredType): TypeDraft => ({
    ...type,
    translations: Array.isArray(type.translations) ? {} : { ...type.translations },
    fields: type.fields.map((field) => draftField(field)),
    _key: nextKey(),
});

function addType(type: StoredType): void {
    const draft = draftType(type);
    form.types.push(draft);
    opened.add(draft._key);
}

const form = useForm({ types: props.types.map((type) => draftType(type)) });

warnWhenDirty(() => form.isDirty && !form.processing);

const fieldType = (value: string): FieldTypeOption | undefined =>
    props.field_types.find((option) => option.value === value);

const fieldGroups = [...Map.groupBy(props.field_types, (option) => option.group)];

const availablePresets = computed(() =>
    props.presets.filter(
        (preset) =>
            !form.types.some(
                (type) =>
                    type.key === preset.key ||
                    type.slug_prefix === preset.slug_prefix ||
                    type.name.trim().toLowerCase() === preset.name.toLowerCase(),
            ),
    ),
);

const linkTargets = computed(() => form.types.filter((type) => type.key !== ''));

function blankType(): StoredType {
    return {
        id: null,
        key: '',
        name: '',
        translations: {},
        slug_prefix: '',
        icon: 'rectangle-stack',
        breadcrumbs: false,
        has_detail_page: true,
        has_index_page: false,
        sellable: false,
        bookable: false,
        admin_only: false,
        fields: [],
        record_count: 0,
        feed_url: null,
        linked_from: [],
    };
}

function addPreset(preset: Preset): void {
    addType({
        ...blankType(),
        key: preset.key,
        name: preset.name,
        slug_prefix: preset.slug_prefix,
        icon: preset.icon,
        sellable: preset.sellable,
        fields: preset.fields,
    });
}

function addCustom(): void {
    addType(blankType());
}

function appendMissing(type: TypeDraft, additions: StoredField[]): void {
    for (const addition of additions) {
        if (!type.fields.some((field) => field.key === addition.key)) {
            type.fields.push(draftField(addition));
        }
    }
}

function setSellable(type: TypeDraft, sellable: boolean): void {
    type.sellable = sellable;

    if (!sellable) {
        return;
    }

    type.bookable = false;
    const keys = props.sellable_fields.map((field) => field.key);

    for (const field of type.fields) {
        if (keys.includes(field.key)) {
            field.translatable = false;
        }
    }

    appendMissing(type, props.sellable_fields);
}

function setBookable(type: TypeDraft, bookable: boolean): void {
    type.bookable = bookable;

    if (bookable) {
        type.sellable = false;
        appendMissing(type, props.bookable_fields);
    }
}

function uniqueFieldKey(type: TypeDraft): string {
    let counter = type.fields.length + 1;
    let key = `field_${counter}`;

    while (type.fields.some((field) => field.key === key)) {
        counter++;
        key = `field_${counter}`;
    }

    return key;
}

function addField(type: TypeDraft, option: FieldTypeOption): void {
    const _key = nextKey();
    type.fields.push({
        _key,
        key: uniqueFieldKey(type),
        type: option.value,
        label: '',
        required: false,
        translatable: option.translatable,
        column: false,
        sortable: false,
        searchable: false,
        filterable: false,
        help: '',
        options: '',
        prefills: null,
        record_type: '',
        multiple: false,
        placement: option.placement,
    });
    opened.add(_key);
}

function removeField(type: TypeDraft, field: FieldDraft): void {
    const position = type.fields.indexOf(field);
    type.fields.splice(position, 1);

    toast({
        text: `${field.label || 'New field'} removed.`,
        duration: 6000,
        action: {
            label: 'Undo',
            run: () => type.fields.splice(Math.min(position, type.fields.length), 0, field),
        },
    });
}

const lostFields = computed(() =>
    form.types.flatMap((type) => {
        const saved = props.types.find((stored) => stored.id === type.id);

        if (!saved || saved.record_count === 0) {
            return [];
        }

        const kept = new Set(
            [
                ...type.fields,
                ...(type.sellable ? props.sellable_fields : []),
                ...(type.bookable ? props.bookable_fields : []),
            ].map((field) => field.key),
        );
        const fields = saved.fields.filter((field) => !kept.has(field.key)).map((field) => field.label || field.key);

        return fields.length ? [{ id: saved.id, name: saved.name, count: saved.record_count, fields }] : [];
    }),
);

const lostHeading = computed(() =>
    lostFields.value.flatMap(({ fields }) => fields).length > 1 ? 'Remove these fields?' : 'Remove this field?',
);

watch(lostFields, (lost) => {
    if (lost.length === 0) {
        modal('confirm-lost-fields').close();
    }
});

function save(): void {
    if (lostFields.value.length > 0) {
        modal('confirm-lost-fields').show();
    } else {
        update();
    }
}

const removing = ref<TypeDraft | null>(null);
const removingInUse = computed(
    () => removing.value !== null && (removing.value.record_count > 0 || removing.value.linked_from.length > 0),
);

function confirmRemove(type: TypeDraft): void {
    removing.value = type;
    modal('confirm-delete-type').show();
}

function dropLocally(type: TypeDraft): void {
    form.types.splice(form.types.indexOf(type), 1);
    removing.value = null;
    modal('confirm-delete-type').close();
}

function removeType(): void {
    const type = removing.value;

    if (!type || removingInUse.value) {
        return;
    }

    if (type.id === null) {
        dropLocally(type);

        return;
    }

    router.delete(`/admin/settings/content-types/${type.id}`, {
        preserveScroll: true,
        preserveState: true,
        onSuccess: () => dropLocally(type),
    });
}

const errors = computed(() => form.errors as Record<string, string | undefined>);
const typeIndex = (type: TypeDraft): number => form.types.indexOf(type);
const typeError = (type: TypeDraft, path: string): string | undefined =>
    errors.value[`types.${typeIndex(type)}.${path}`];
const fieldError = (type: TypeDraft, position: number, path: string): string | undefined =>
    typeError(type, `fields.${position}.${path}`);

function revealErrors(failed: Record<string, string>): void {
    for (const key of Object.keys(failed)) {
        const [root, typePosition, section, fieldPosition] = key.split('.');

        if (root !== 'types') {
            continue;
        }

        const type = form.types[Number(typePosition)];

        if (!type) {
            continue;
        }

        opened.add(type._key);

        if (section === 'fields') {
            const field = type.fields[Number(fieldPosition)];

            if (field) {
                opened.add(field._key);
            }
        }
    }
}

function update(): void {
    modal('confirm-lost-fields').close();
    form.transform((data) => ({
        types: data.types.map(
            ({ _key: _unusedKey, record_count: _count, feed_url: _feed, linked_from: _linked, fields, ...type }) => ({
                ...type,
                fields: fields.map(({ _key: _fieldKey, ...field }) => field),
            }),
        ),
    })).put('/admin/settings/content-types', {
        preserveScroll: true,
        onSuccess: () => {
            const wasOpen = form.types.map((type) => opened.has(type._key));
            opened.clear();
            form.types = props.types.map((type) => draftType(type));
            form.types.forEach((type, position) => wasOpen[position] && opened.add(type._key));
            form.defaults();
        },
        onError: revealErrors,
    });
}

const lossIn = ({ name, count, fields }: { name: string; count: number; fields: string[] }): string =>
    `${name} has ${count === 1 ? '1 record' : `${count} records`}. Anything saved in ${new Intl.ListFormat('en').format(fields)} will be lost.`;

const recordsInUse = (count: number): string =>
    count === 1
        ? 'Delete its 1 record before removing this type.'
        : `Delete its ${count} records before removing this type.`;
</script>

<template>
    <AdminLayout title="Content types">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Content types</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid items-start gap-10 md:grid-cols-5">
            <div class="grid gap-4 md:col-span-3">
                <div>
                    <Label>Content types</Label>
                    <Text variant="subtle" class="mt-1"
                        >Reusable types of content such as products, services or events, each with its own fields and
                        pages.</Text
                    >
                </div>

                <form class="grid gap-10" @submit.prevent="save">
                    <div class="grid gap-4">
                        <EmptyState
                            v-if="form.types.length === 0"
                            icon="rectangle-stack"
                            heading="No content types yet"
                            text="Add a preset or a custom type below."
                        />
                        <VueDraggable
                            v-else
                            v-model="form.types"
                            handle="[data-type-handle]"
                            data-reorder-list
                            :animation="150"
                            class="grid gap-3"
                        >
                            <div
                                v-for="(type, index) in form.types"
                                :key="type._key"
                                class="overflow-hidden rounded-lg border border-zinc-200 dark:border-white/10"
                            >
                                <div class="flex items-center gap-2 bg-zinc-50 py-1.5 pr-1.5 pl-2 dark:bg-white/5">
                                    <ReorderHandle
                                        data-type-handle
                                        v-model="form.types"
                                        :index="index"
                                        :name="type.name || 'Untitled type'"
                                    />
                                    <Icon
                                        :name="(type.icon || 'rectangle-stack') as IconName"
                                        class="size-4 shrink-0 text-zinc-400"
                                    />
                                    <button
                                        type="button"
                                        :aria-expanded="opened.has(type._key)"
                                        class="relative min-w-0 flex-1 touch-target-y text-left"
                                        @click="toggle(type._key)"
                                    >
                                        <Heading class="truncate text-sm!">{{ type.name || 'Untitled type' }}</Heading>
                                    </button>
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="subtle"
                                        square
                                        :icon="opened.has(type._key) ? 'chevron-up' : 'chevron-down'"
                                        :aria-expanded="opened.has(type._key)"
                                        icon-variant="micro"
                                        tooltip="Toggle"
                                        :aria-label="`Settings for ${type.name || 'Untitled type'}`"
                                        @click="toggle(type._key)"
                                    />
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="subtle"
                                        square
                                        icon="x-mark"
                                        tooltip="Remove"
                                        :aria-label="`Remove ${type.name || 'Untitled type'}`"
                                        @click="confirmRemove(type)"
                                    />
                                </div>

                                <div v-if="opened.has(type._key)" class="grid gap-6 p-4">
                                    <div class="grid items-start gap-4 sm:grid-cols-2">
                                        <Input
                                            v-model="type.name"
                                            label="Name"
                                            placeholder="Products"
                                            :error="typeError(type, 'name')"
                                        />
                                        <Input
                                            v-for="extra in extra_locales"
                                            :key="extra.code"
                                            v-model="type.translations[extra.code]"
                                            :label="`Name in ${extra.name}`"
                                            :placeholder="type.name"
                                            :error="typeError(type, `translations.${extra.code}`)"
                                        />
                                        <Input
                                            v-model="type.slug_prefix"
                                            label="Web address"
                                            description="The first part of each record’s address, such as products in /products/my-item."
                                            placeholder="products"
                                            :error="typeError(type, 'slug_prefix')"
                                        />
                                        <Input
                                            v-if="type.feed_url && type.has_detail_page && !type.admin_only"
                                            :model-value="type.feed_url"
                                            label="RSS feed"
                                            readonly
                                            copyable
                                        />
                                    </div>

                                    <Switch
                                        v-model="type.admin_only"
                                        label="Admin only"
                                        description="Keeps these records off the site, for internal lists like clients or leads. Their documents are private."
                                        align="left"
                                    />

                                    <template v-if="!type.admin_only">
                                        <Switch
                                            v-model="type.breadcrumbs"
                                            label="Show breadcrumbs"
                                            description="Adds the trail back to the home page on every record of this type."
                                            align="left"
                                        />
                                        <Switch
                                            v-model="type.has_detail_page"
                                            label="Give each record its own page"
                                            description="Off when the records only feed cards. Cards stop linking anywhere and the records leave the sitemap and site search."
                                            align="left"
                                        />
                                        <Switch
                                            v-model="type.has_index_page"
                                            :label="
                                                type.slug_prefix
                                                    ? `Add a page at /${type.slug_prefix} that lists them all`
                                                    : 'Add a page that lists them all'
                                            "
                                            description="It shows every published record of this type. A page of your own at the same address is shown instead."
                                            align="left"
                                        />
                                        <Switch
                                            :model-value="type.sellable"
                                            label="Sell these records"
                                            description="Adds price, billing and shipping fields, and a buy button once Stripe is connected."
                                            align="left"
                                            @update:model-value="(value: boolean) => setSellable(type, value)"
                                        />
                                        <Switch
                                            :model-value="type.bookable"
                                            label="Take bookings for these records"
                                            description="Adds length, price and location fields, so each record is a service visitors can book with the Booking block."
                                            align="left"
                                            @update:model-value="(value: boolean) => setBookable(type, value)"
                                        />
                                    </template>

                                    <div class="grid gap-3">
                                        <div class="flex items-center justify-between gap-3">
                                            <Label>Fields</Label>
                                            <Dropdown align="end">
                                                <template #trigger>
                                                    <Button
                                                        type="button"
                                                        size="sm"
                                                        icon="plus"
                                                        icon-trailing="chevron-down"
                                                        >Add field</Button
                                                    >
                                                </template>
                                                <Menu>
                                                    <MenuGroup
                                                        v-for="[group, options] in fieldGroups"
                                                        :key="group"
                                                        :heading="group"
                                                    >
                                                        <MenuItem
                                                            v-for="option in options"
                                                            :key="option.value"
                                                            :icon="option.icon as IconName"
                                                            @select="addField(type, option)"
                                                            >{{ option.label }}</MenuItem
                                                        >
                                                    </MenuGroup>
                                                </Menu>
                                            </Dropdown>
                                        </div>

                                        <Text v-if="type.fields.length === 0" variant="subtle"
                                            >No custom fields. Records still have a title, description, slug and
                                            SEO.</Text
                                        >
                                        <VueDraggable
                                            v-else
                                            v-model="type.fields"
                                            handle="[data-field-handle]"
                                            data-reorder-list
                                            :animation="150"
                                            class="grid gap-2"
                                        >
                                            <div
                                                v-for="(field, position) in type.fields"
                                                :key="field._key"
                                                class="overflow-hidden rounded-lg border border-zinc-200 dark:border-white/10"
                                            >
                                                <div
                                                    class="flex items-center gap-2 bg-zinc-50 py-1.5 pr-1.5 pl-2 dark:bg-white/5"
                                                >
                                                    <ReorderHandle
                                                        data-field-handle
                                                        v-model="type.fields"
                                                        :index="position"
                                                        :name="field.label || 'New field'"
                                                    />
                                                    <button
                                                        type="button"
                                                        :aria-expanded="opened.has(field._key)"
                                                        class="relative min-w-0 flex-1 touch-target-y text-left"
                                                        @click="toggle(field._key)"
                                                    >
                                                        <Heading class="truncate text-sm!">{{
                                                            field.label || 'New field'
                                                        }}</Heading>
                                                    </button>
                                                    <div class="w-28 shrink-0">
                                                        <Select
                                                            v-model="field.placement"
                                                            size="sm"
                                                            :aria-label="`Place of ${field.label || 'New field'} on the record page`"
                                                        >
                                                            <SelectOption
                                                                v-for="placement in placements"
                                                                :key="placement.value"
                                                                :value="placement.value"
                                                                :label="placement.label"
                                                            />
                                                        </Select>
                                                    </div>
                                                    <Button
                                                        type="button"
                                                        size="sm"
                                                        variant="subtle"
                                                        square
                                                        :icon="opened.has(field._key) ? 'chevron-up' : 'chevron-down'"
                                                        :aria-expanded="opened.has(field._key)"
                                                        icon-variant="micro"
                                                        tooltip="Toggle"
                                                        :aria-label="`Settings for ${field.label || 'New field'}`"
                                                        @click="toggle(field._key)"
                                                    />
                                                    <Button
                                                        type="button"
                                                        size="sm"
                                                        variant="subtle"
                                                        square
                                                        icon="x-mark"
                                                        tooltip="Remove field"
                                                        :aria-label="`Remove ${field.label || 'New field'}`"
                                                        @click="removeField(type, field)"
                                                    />
                                                </div>

                                                <div
                                                    v-if="opened.has(field._key)"
                                                    class="grid items-start gap-3 p-4 sm:grid-cols-2"
                                                >
                                                    <Input
                                                        v-model="field.label"
                                                        label="Label"
                                                        :error="fieldError(type, position, 'label')"
                                                    />
                                                    <Input
                                                        v-model="field.key"
                                                        label="Key"
                                                        :error="fieldError(type, position, 'key')"
                                                    />
                                                    <Select
                                                        v-model="field.type"
                                                        label="Type"
                                                        :error="fieldError(type, position, 'type')"
                                                    >
                                                        <optgroup
                                                            v-for="[group, options] in fieldGroups"
                                                            :key="group"
                                                            :label="group"
                                                        >
                                                            <SelectOption
                                                                v-for="option in options"
                                                                :key="option.value"
                                                                :value="option.value"
                                                                :label="option.label"
                                                            />
                                                        </optgroup>
                                                    </Select>
                                                    <Input
                                                        v-model="field.help"
                                                        label="Help text"
                                                        :error="fieldError(type, position, 'help')"
                                                    />
                                                    <template v-if="field.type === 'relationship'">
                                                        <Select
                                                            v-model="field.record_type"
                                                            variant="listbox"
                                                            label="Links to"
                                                            placeholder="Choose a content type"
                                                            :error="fieldError(type, position, 'record_type')"
                                                        >
                                                            <SelectOption
                                                                v-for="target in linkTargets"
                                                                :key="target.key"
                                                                :value="target.key"
                                                                :label="target.name || target.key"
                                                            />
                                                        </Select>
                                                        <div class="flex items-end pb-2 sm:self-end">
                                                            <Switch
                                                                v-model="field.multiple"
                                                                label="Allow several"
                                                                align="left"
                                                            />
                                                        </div>
                                                    </template>
                                                    <Textarea
                                                        v-if="fieldType(field.type)?.options"
                                                        v-model="field.options"
                                                        label="Options"
                                                        description="One option per line."
                                                        class="sm:col-span-2"
                                                        :rows="3"
                                                    />
                                                    <div
                                                        class="flex flex-wrap items-center gap-x-6 gap-y-3 sm:col-span-2"
                                                    >
                                                        <Switch
                                                            v-model="field.required"
                                                            label="Required"
                                                            align="left"
                                                        />
                                                        <Switch
                                                            v-if="fieldType(field.type)?.can_translate ?? true"
                                                            v-model="field.translatable"
                                                            label="Translatable"
                                                            align="left"
                                                        />
                                                        <Switch
                                                            v-model="field.column"
                                                            label="Show in list"
                                                            align="left"
                                                        />
                                                        <Switch
                                                            v-if="!fieldType(field.type)?.list"
                                                            v-model="field.sortable"
                                                            label="Sortable"
                                                            align="left"
                                                        />
                                                        <Switch
                                                            v-model="field.searchable"
                                                            label="Searchable"
                                                            align="left"
                                                        />
                                                        <Switch
                                                            v-if="fieldType(field.type)?.filterable"
                                                            v-model="field.filterable"
                                                            label="Filterable"
                                                            align="left"
                                                        />
                                                    </div>
                                                </div>
                                            </div>
                                        </VueDraggable>
                                    </div>
                                </div>
                            </div>
                        </VueDraggable>

                        <div>
                            <Dropdown>
                                <template #trigger>
                                    <Button type="button" size="sm" icon="plus" icon-trailing="chevron-down"
                                        >Add</Button
                                    >
                                </template>
                                <Menu>
                                    <MenuItem
                                        v-for="preset in availablePresets"
                                        :key="preset.key"
                                        :icon="preset.icon as IconName"
                                        @select="addPreset(preset)"
                                        >{{ preset.name }}</MenuItem
                                    >
                                    <MenuSeparator v-if="availablePresets.length > 0" />
                                    <MenuItem icon="pencil-square" @select="addCustom">Custom type</MenuItem>
                                </Menu>
                            </Dropdown>
                        </div>
                    </div>

                    <SaveBar v-if="can_edit" sticky :loading="form.processing" />
                </form>
            </div>
        </div>

        <Modal
            name="confirm-delete-type"
            :heading="removingInUse ? 'Type in use' : 'Delete content type?'"
            class="md:w-96"
        >
            <template v-if="removing && removingInUse">
                <div class="grid gap-2">
                    <Text v-if="removing.record_count > 0">{{ recordsInUse(removing.record_count) }}</Text>
                    <Text v-if="removing.linked_from.length > 0"
                        >Other content types link to it. Remove these fields first:
                        {{ removing.linked_from.join(', ') }}.</Text
                    >
                </div>
                <div class="mt-6 flex justify-end">
                    <ModalClose>
                        <Button variant="ghost">Close</Button>
                    </ModalClose>
                </div>
            </template>
            <template v-else>
                <Text>The type and its blueprint are removed. This cannot be undone.</Text>
                <div class="mt-6 flex justify-end gap-2">
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button variant="danger" @click="removeType">Delete</Button>
                </div>
            </template>
        </Modal>

        <Modal name="confirm-lost-fields" :heading="lostHeading" class="md:w-96">
            <div class="grid gap-2">
                <Text v-for="lost in lostFields" :key="lost.id ?? lost.name">{{ lossIn(lost) }}</Text>
            </div>
            <div class="mt-6 flex justify-end gap-2">
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="update">Remove and save</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
