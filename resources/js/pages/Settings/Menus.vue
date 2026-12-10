<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { VueDraggable } from 'vue-draggable-plus';
import { computed, ref } from 'vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Description,
    FieldError,
    Heading,
    Icon,
    Input,
    Label,
    Link,
    Modal,
    ModalClose,
    Select,
    SelectOption,
    Switch,
    Text,
    Tooltip,
} from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

type ItemType = 'page' | 'link' | 'heading' | 'account';

interface MenuItem {
    _key: string;
    type: ItemType;
    appearance: 'link' | 'button' | 'icon';
    target: '_self' | '_blank';
    label: string;
    page_id: number | string | null;
    url: string;
    icon: string;
    icon_name: string;
    badge: string;
    badgeColor: string;
    open: boolean;
}

interface Menu {
    key: string;
    name: string;
    builtin: boolean;
    display: {
        background: boolean;
        position: 'left' | 'right';
        sticky: boolean;
        mobile: 'collapse' | 'hide' | 'toggle';
    };
    items: Record<string, MenuItem[]>;
    design: boolean;
}

type StoredItem = Omit<MenuItem, '_key' | 'open'>;
type StoredMenu = Omit<Menu, 'items' | 'design'> & { items: Record<string, StoredItem[]> };

const props = defineProps<{
    menus: StoredMenu[];
    pages: { id: number; title: string }[];
    auth_pages: { value: string; label: string }[];
    icons: string[];
    badge_colors: string[];
    locale: string;
    locales: { code: string; name: string }[];
    can_edit: boolean;
}>();

let sequence = 0;
const nextKey = (): string => String(sequence++);

function hydrate(menu: StoredMenu): Menu {
    const items: Record<string, MenuItem[]> = {};

    for (const { code } of props.locales) {
        items[code] = (menu.items[code] ?? []).map((item) => ({ ...item, _key: nextKey(), open: false }));
    }

    return { ...menu, items, design: false };
}

const form = useForm({ menus: props.menus.map(hydrate) });

warnWhenDirty(() => form.isDirty && !form.processing);

const locale = ref(props.locale);
const multiLocale = computed(() => props.locales.length > 1);

function switchLocale(): void {
    const codes = props.locales.map((option) => option.code);
    const index = codes.indexOf(locale.value);

    locale.value = codes[(index + 1) % codes.length] ?? locale.value;
}

const builtinMenus = computed(() => form.menus.filter((menu) => menu.builtin));
const customMenus = computed(() => form.menus.filter((menu) => !menu.builtin));
const indexOf = (menu: Menu): number => form.menus.indexOf(menu);

function blankItem(type: ItemType): MenuItem {
    return {
        _key: nextKey(),
        type,
        appearance: 'link',
        target: '_self',
        label: '',
        page_id: null,
        url: '',
        icon: '',
        icon_name: '',
        badge: '',
        badgeColor: 'zinc',
        open: true,
    };
}

function addItem(menu: Menu, type: ItemType = 'page'): void {
    (menu.items[locale.value] ??= []).push(blankItem(type));
}

function addMenu(): void {
    const items: Record<string, MenuItem[]> = {};

    for (const { code } of props.locales) {
        items[code] = [];
    }

    form.menus.push({
        key: crypto.randomUUID(),
        name: '',
        builtin: false,
        display: { background: true, position: 'left', sticky: false, mobile: 'collapse' },
        items,
        design: false,
    });
}

const removing = ref<{ menu: Menu; item: MenuItem } | null>(null);
const removingMenu = ref<Menu | null>(null);

function confirmRemoveItem(menu: Menu, item: MenuItem): void {
    removing.value = { menu, item };
    modal('remove-item').show();
}

function removeItem(): void {
    if (removing.value) {
        const items = removing.value.menu.items[locale.value] ?? [];
        items.splice(items.indexOf(removing.value.item), 1);
    }

    removing.value = null;
    modal('remove-item').close();
}

function confirmRemoveMenu(menu: Menu): void {
    removingMenu.value = menu;
    modal('remove-menu').show();
}

function removeMenu(): void {
    if (removingMenu.value && !removingMenu.value.builtin) {
        form.menus.splice(indexOf(removingMenu.value), 1);
    }

    removingMenu.value = null;
    modal('remove-menu').close();
}

const itemTitle = (item: MenuItem): string =>
    item.label !== '' ? item.label : item.type === 'account' ? 'Account' : 'New Item';

const lucideIcons = 'https://lucide.dev/icons';
const urlPlaceholder = 'https://example.com, /about, or #contact';

const iconLabel = (name: string): string => name.replace(/-/g, ' ');

function errorFor(menu: Menu, position: number, field: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[
        `menus.${indexOf(menu)}.items.${locale.value}.${position}.${field}`
    ];
}

function menuError(menu: Menu, field: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[`menus.${indexOf(menu)}.${field}`];
}

function revealErrors(errors: Record<string, string>): void {
    const codes = props.locales.map((option) => option.code);
    const errored: string[] = [];

    for (const key of Object.keys(errors)) {
        const [root, menuIndex, section, code, position] = key.split('.');

        if (root !== 'menus' || section !== 'items' || code === undefined || !codes.includes(code)) {
            continue;
        }

        const item = form.menus[Number(menuIndex)]?.items[code]?.[Number(position)];

        if (item) {
            item.open = true;
        }
        if (!errored.includes(code)) {
            errored.push(code);
        }
    }

    if (errored.length > 0 && !errored.includes(locale.value)) {
        locale.value = errored[0] ?? locale.value;
    }
}

function update(): void {
    form.transform((data) => ({
        menus: data.menus.map(({ design: _design, items, ...menu }) => ({
            ...menu,
            items: Object.fromEntries(
                Object.entries(items).map(([code, list]) => [
                    code,
                    list.map(({ _key: _unused, open: _open, ...item }) => item),
                ]),
            ),
        })),
    })).put('/admin/settings/menus', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
        onError: revealErrors,
    });
}
</script>

<template>
    <AdminLayout title="Menus">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Menus</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="grid items-start gap-10 md:grid-cols-5" @submit.prevent="update">
            <div class="grid gap-10 md:col-span-3">
                <template v-for="menu in [...builtinMenus, ...customMenus]" :key="menu.key">
                    <section>
                        <div v-if="menu === customMenus[0]" class="mb-6 flex items-center gap-3">
                            <Label>Custom menus</Label>
                            <Tooltip v-if="multiLocale" content="Change language">
                                <Badge as="button" size="sm" class="py-0.5! text-xs" @click.prevent="switchLocale">{{
                                    locale.toUpperCase()
                                }}</Badge>
                            </Tooltip>
                        </div>

                        <div
                            class="mb-2 flex items-center justify-between gap-3"
                            :class="
                                !menu.builtin && menu !== customMenus[0]
                                    ? 'border-t-2 border-zinc-200 pt-6 dark:border-white/20'
                                    : ''
                            "
                        >
                            <div v-if="menu.builtin" class="flex items-center gap-3">
                                <Label>{{ menu.key === 'header' ? 'Header menu' : 'Footer menu' }}</Label>
                                <Tooltip v-if="multiLocale" content="Change language">
                                    <Badge
                                        as="button"
                                        size="sm"
                                        class="py-0.5! text-xs"
                                        @click.prevent="switchLocale"
                                        >{{ locale.toUpperCase() }}</Badge
                                    >
                                </Tooltip>
                            </div>
                            <template v-else>
                                <Label>Name:</Label>
                                <div class="flex-1">
                                    <Input
                                        v-model="menu.name"
                                        size="sm"
                                        placeholder="e.g. Main Menu"
                                        class="max-w-xs"
                                        :error="menuError(menu, 'name')"
                                    />
                                </div>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="subtle"
                                    icon="cog-6-tooth"
                                    tooltip="Design options"
                                    :class="menu.design ? 'text-(--color-accent)' : ''"
                                    @click="menu.design = !menu.design"
                                />
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="subtle"
                                    icon="trash"
                                    tooltip="Delete menu"
                                    @click="confirmRemoveMenu(menu)"
                                />
                            </template>
                        </div>

                        <div
                            v-if="!menu.builtin && menu.design"
                            class="mb-4 grid gap-4 rounded-lg border border-zinc-200 p-4 dark:border-white/10"
                        >
                            <div class="grid gap-4 sm:grid-cols-2">
                                <Select v-model="menu.display.position" label="Position">
                                    <SelectOption value="left">Left</SelectOption>
                                    <SelectOption value="right">Right</SelectOption>
                                </Select>
                                <Select v-model="menu.display.mobile" label="On mobile">
                                    <SelectOption value="collapse">Stack above content</SelectOption>
                                    <SelectOption value="toggle">Toggleable</SelectOption>
                                    <SelectOption value="hide">Hide</SelectOption>
                                </Select>
                            </div>
                            <div class="grid gap-4 sm:grid-cols-2">
                                <Switch v-model="menu.display.background" label="Background panel" align="left" />
                                <Switch v-model="menu.display.sticky" label="Sticky on scroll" align="left" />
                            </div>
                        </div>

                        <VueDraggable
                            v-if="(menu.items[locale] ?? []).length > 0"
                            :model-value="menu.items[locale]"
                            @update:model-value="(items: MenuItem[]) => (menu.items[locale] = items)"
                            handle="[data-item-handle]"
                            :animation="150"
                            class="grid gap-3"
                        >
                            <div
                                v-for="(item, position) in menu.items[locale]"
                                :key="item._key"
                                class="overflow-hidden rounded-lg border border-zinc-200 dark:border-white/10"
                            >
                                <div class="flex items-center gap-2 bg-zinc-50 py-1.5 pr-1.5 pl-2 dark:bg-white/5">
                                    <button
                                        type="button"
                                        data-item-handle
                                        aria-label="Drag to reorder"
                                        class="shrink-0 cursor-grab text-zinc-400 hover:text-zinc-600 dark:hover:text-zinc-200"
                                    >
                                        <Icon name="bars-3" class="size-5" />
                                    </button>
                                    <button
                                        type="button"
                                        class="min-w-0 flex-1 text-left"
                                        @click="item.open = !item.open"
                                    >
                                        <Heading class="truncate text-sm!">{{ itemTitle(item) }}</Heading>
                                    </button>
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="subtle"
                                        square
                                        :icon="item.open ? 'chevron-up' : 'chevron-down'"
                                        icon-variant="micro"
                                        tooltip="Toggle"
                                        @click="item.open = !item.open"
                                    />
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="subtle"
                                        square
                                        icon="x-mark"
                                        tooltip="Remove"
                                        @click="confirmRemoveItem(menu, item)"
                                    />
                                </div>

                                <div v-if="item.open" class="grid items-start gap-4 p-4 sm:grid-cols-2">
                                    <Input
                                        v-if="item.type !== 'account'"
                                        v-model="item.label"
                                        :label="item.type === 'heading' ? 'Heading' : 'Label'"
                                        :placeholder="item.type === 'heading' ? 'e.g. Guides' : undefined"
                                        :error="errorFor(menu, position, 'label')"
                                    />

                                    <Select v-model="item.type" label="Type" :error="errorFor(menu, position, 'type')">
                                        <SelectOption value="page">Page</SelectOption>
                                        <SelectOption value="link">Custom Link</SelectOption>
                                        <SelectOption value="account">Account</SelectOption>
                                        <SelectOption v-if="!menu.builtin || menu.key === 'footer'" value="heading"
                                            >Group heading</SelectOption
                                        >
                                    </Select>

                                    <template v-if="item.type === 'account'">
                                        <Select
                                            v-model="item.appearance"
                                            label="Appearance"
                                            :error="errorFor(menu, position, 'appearance')"
                                        >
                                            <SelectOption value="link">Link</SelectOption>
                                            <SelectOption value="button">Button</SelectOption>
                                        </Select>
                                        <Text variant="subtle" class="sm:col-span-2"
                                            >Shows “Log in” (and “Sign up” when registration is open) to visitors, and
                                            “Account” to signed-in members. Members log out from their account
                                            page.</Text
                                        >
                                    </template>

                                    <template v-if="item.type === 'page' || item.type === 'link'">
                                        <Select
                                            v-model="item.appearance"
                                            label="Appearance"
                                            :error="errorFor(menu, position, 'appearance')"
                                        >
                                            <SelectOption value="link">Link</SelectOption>
                                            <SelectOption value="button">Button</SelectOption>
                                            <SelectOption v-if="menu.key === 'header'" value="icon">Icon</SelectOption>
                                        </Select>

                                        <Select
                                            v-model="item.target"
                                            label="Target"
                                            :error="errorFor(menu, position, 'target')"
                                        >
                                            <SelectOption value="_self">Same Window</SelectOption>
                                            <SelectOption value="_blank">New Window</SelectOption>
                                        </Select>

                                        <div
                                            v-if="menu.key === 'header' && item.appearance === 'icon'"
                                            class="grid gap-2 sm:col-span-2"
                                        >
                                            <Input
                                                v-model="item.icon_name"
                                                label="Lucide icon"
                                                placeholder="e.g. search, menu, shopping-cart"
                                                :error="errorFor(menu, position, 'icon_name')"
                                            />
                                            <Description>
                                                Any icon name from
                                                <Link :href="lucideIcons" external>lucide.dev/icons</Link>. Brand logos
                                                are not included.
                                            </Description>
                                        </div>

                                        <Input
                                            v-if="item.type === 'link'"
                                            v-model="item.url"
                                            label="URL"
                                            :placeholder="urlPlaceholder"
                                            class="sm:col-span-2"
                                            :error="errorFor(menu, position, 'url')"
                                        />
                                        <Select
                                            v-if="item.type === 'page'"
                                            v-model="item.page_id"
                                            variant="listbox"
                                            label="Select Page"
                                            placeholder="Choose a page..."
                                            searchable
                                            class="sm:col-span-2"
                                            :error="errorFor(menu, position, 'page_id')"
                                        >
                                            <SelectOption
                                                v-for="page in pages"
                                                :key="page.id"
                                                :value="page.id"
                                                :label="page.title"
                                            />
                                            <SelectOption
                                                v-for="option in auth_pages"
                                                :key="option.value"
                                                :value="option.value"
                                                :label="option.label"
                                            />
                                        </Select>
                                    </template>

                                    <template v-if="item.type !== 'heading' && item.type !== 'account'">
                                        <Select
                                            v-if="!menu.builtin"
                                            v-model="item.icon"
                                            variant="listbox"
                                            label="Icon"
                                            placeholder="No icon"
                                            searchable
                                            clearable
                                            :error="errorFor(menu, position, 'icon')"
                                        >
                                            <SelectOption
                                                v-for="icon in icons"
                                                :key="icon"
                                                :value="icon"
                                                :label="iconLabel(icon)"
                                            >
                                                <span class="flex items-center gap-2">
                                                    <Icon
                                                        :name="icon as IconName"
                                                        variant="mini"
                                                        class="size-4 shrink-0"
                                                    />
                                                    {{ iconLabel(icon) }}
                                                </span>
                                            </SelectOption>
                                        </Select>

                                        <div class="grid grid-cols-2 gap-3">
                                            <Input
                                                v-model="item.badge"
                                                label="Badge"
                                                placeholder="e.g. New"
                                                :error="errorFor(menu, position, 'badge')"
                                            />
                                            <Select
                                                v-model="item.badgeColor"
                                                label="Badge color"
                                                :error="errorFor(menu, position, 'badgeColor')"
                                            >
                                                <SelectOption
                                                    v-for="color in badge_colors"
                                                    :key="color"
                                                    :value="color"
                                                    :label="color.charAt(0).toUpperCase() + color.slice(1)"
                                                />
                                            </Select>
                                        </div>
                                    </template>
                                </div>
                            </div>
                        </VueDraggable>
                        <Text v-else class="mt-4">No menu items yet. Add your first one below.</Text>

                        <FieldError :message="menuError(menu, `items.${locale}`)" class="mt-2" />

                        <div class="mt-6 flex flex-wrap items-center gap-3">
                            <Button type="button" size="sm" icon="plus" @click="addItem(menu)">Add item</Button>
                            <Button
                                v-if="!menu.builtin"
                                type="button"
                                size="sm"
                                variant="subtle"
                                icon="bars-3-bottom-left"
                                @click="addItem(menu, 'heading')"
                                >Add group heading</Button
                            >
                        </div>
                    </section>
                </template>

                <div>
                    <template v-if="customMenus.length === 0">
                        <Label>Custom menus</Label>
                        <Text class="mt-4">No custom menus yet. Add your first one below.</Text>
                    </template>
                    <Button type="button" size="sm" icon="plus" class="mt-6" @click="addMenu">Add menu</Button>
                </div>

                <div v-if="can_edit" class="flex flex-wrap items-center gap-3">
                    <Button type="submit" variant="primary" icon="check" :loading="form.processing">Update</Button>
                </div>
            </div>
        </form>

        <Modal name="remove-item" heading="Remove menu item?" class="min-w-sm">
            <Text>
                {{
                    removing && removing.item.label !== ''
                        ? `“${removing.item.label}” will be removed from this menu.`
                        : 'This item will be removed from this menu.'
                }}
            </Text>
            <div class="mt-6 flex justify-end gap-2">
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="removeItem">Remove</Button>
            </div>
        </Modal>

        <Modal name="remove-menu" heading="Delete menu?" class="min-w-sm">
            <Text>
                {{
                    removingMenu && removingMenu.name !== ''
                        ? `“${removingMenu.name}” and all of its items will be deleted.`
                        : 'This menu and all of its items will be deleted.'
                }}
            </Text>
            <div class="mt-6 flex justify-end gap-2">
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="removeMenu">Delete</Button>
            </div>
        </Modal>
    </AdminLayout>
</template>
