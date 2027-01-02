<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import { computed } from 'vue';
import logo from '@/../images/logo-icon.svg';
import EditingPresence from '@/components/admin/EditingPresence.vue';
import { forgetRecent } from '@/components/admin/recent';
import { modal } from '@/lib/modals';
import {
    Dropdown,
    Header,
    Heading,
    Icon,
    Main,
    Menu,
    MenuItem,
    MenuSeparator,
    ModalTrigger,
    Profile,
    Sidebar,
    SidebarBrand,
    SidebarCollapse,
    SidebarGroup,
    SidebarHeader,
    SidebarItem,
    SidebarNav,
    SidebarToggle,
    Spacer,
    Text,
} from '@/components/ui';
import { isCurrent, useAdmin, type AdminNavGroup, type AdminNavItem } from '@/lib/admin';
import { openMediaGallery } from '@/lib/media';
import { commandKey } from '@/lib/shortcuts';
import { closeSidebar, sidebar } from '@/lib/sidebar';

const props = defineProps<{ title?: string }>();

const { admin, currentSection, url } = useAdmin();

const user = computed(() => admin.value?.user ?? { name: '', email: '', photo_url: null });

const groupNames: Record<AdminNavGroup, string> = {
    content: 'Content',
    customers: 'Customers',
    manage: 'Manage',
};

const groups = computed(() =>
    ([null, 'content', 'customers', 'manage'] as const)
        .map((key) => ({ key, items: (admin.value?.items ?? []).filter((item) => item.group === key) }))
        .filter((group) => group.items.length > 0),
);

function select(item: AdminNavItem) {
    if (item.action !== 'media') {
        return;
    }

    if (sidebar.mobileOpen) {
        closeSidebar();
        requestAnimationFrame(openMediaGallery);
    } else {
        openMediaGallery();
    }
}

function logout() {
    forgetRecent();
    router.post('/logout');
}
</script>

<template>
    <Head :title="props.title" />

    <a
        href="#main"
        :inert="sidebar.mobileOpen"
        class="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-lg focus:bg-white focus:px-4 focus:py-2 focus:text-sm focus:font-medium focus:text-zinc-800 focus:shadow-lg dark:focus:bg-zinc-700 dark:focus:text-white"
        >Skip to content</a
    >
    <div class="flex min-h-screen bg-white dark:bg-zinc-800">
        <Sidebar class="border-r border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
            <SidebarHeader>
                <SidebarBrand :name="admin?.site_name ?? 'Wire Up'" href="/" :logo="logo" external />
                <SidebarCollapse />
            </SidebarHeader>
            <SidebarNav v-if="admin">
                <div
                    v-for="group in groups"
                    :key="group.key ?? 'top'"
                    :role="group.key ? 'group' : undefined"
                    :aria-label="group.key ? groupNames[group.key] : undefined"
                    class="flex flex-col not-first:mt-4"
                >
                    <SidebarItem
                        v-for="item in group.items"
                        :key="item.href ?? item.label"
                        :icon="item.icon"
                        :href="item.href ?? undefined"
                        :current="item.href !== null && isCurrent(url, item.href)"
                        :badge="item.badge"
                        :label="item.label"
                        @click="select(item)"
                    >
                        {{ item.label }}
                    </SidebarItem>
                    <SidebarGroup
                        v-if="group.key === 'manage' && admin.settings.length"
                        heading="Settings"
                        expandable
                        :expanded="currentSection !== null"
                        storage="wireup.sidebar.settings"
                    >
                        <template #icon>
                            <span class="relative inline-flex shrink-0">
                                <Icon name="cog-6-tooth" variant="outline" class="size-4" />
                                <span
                                    v-if="admin.update_available"
                                    class="absolute -end-0.5 -top-0.5 size-2 animate-pulse rounded-full motion-reduce:animate-none bg-red-500"
                                />
                            </span>
                        </template>
                        <SidebarItem
                            v-for="section in admin.settings"
                            :key="section.key"
                            :href="section.href"
                            :current="currentSection?.key === section.key"
                            :badge="section.badge"
                            :label="section.label"
                        >
                            {{ section.label }}
                        </SidebarItem>
                    </SidebarGroup>
                </div>
            </SidebarNav>
            <Spacer />
            <div
                class="sticky -bottom-4 z-10 -mx-4 -mb-4 grid gap-4 bg-zinc-50 px-4 pt-2 pb-4 group-data-[collapsed]/sidebar:lg:-mx-2 group-data-[collapsed]/sidebar:lg:px-2 dark:bg-zinc-900"
                data-sidebar-foot
            >
                <SidebarItem
                    icon="question-mark-circle"
                    href="/admin/help"
                    :current="isCurrent(url, '/admin/help')"
                    label="Help"
                    >Help</SidebarItem
                >
                <Text size="xs" variant="subtle" class="px-2 group-data-[collapsed]/sidebar:lg:hidden">
                    Made with
                    <a
                        :href="'https://wire-up.dev'"
                        target="_blank"
                        class="relative inline-block touch-target-y underline"
                        >Wire Up</a
                    >
                    {{ admin?.version }}
                </Text>
            </div>
        </Sidebar>

        <div class="flex min-w-0 flex-1 flex-col" :inert="sidebar.mobileOpen">
            <Header class="border-b max-md:px-4 border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
                <SidebarToggle />
                <div
                    class="flex min-w-0 items-center max-md:[&:has([data-breadcrumbs-menu])_nav[aria-label=Breadcrumb]]:hidden max-md:[&_nav[aria-label=Breadcrumb]_li:not(:last-child)]:hidden max-md:[&_nav[aria-label=Breadcrumb]_li>span]:hidden"
                >
                    <slot name="header" />
                </div>
                <Spacer class="max-md:-ms-2" />
                <EditingPresence class="me-3 shrink-0 empty:hidden" />
                <ModalTrigger name="admin-search" shortcut="cmd.k">
                    <button
                        type="button"
                        class="relative flex h-10 w-10 shrink-0 items-center rounded-lg bg-zinc-800/5 text-sm hover:bg-zinc-800/10 lg:w-48 lg:ps-10 lg:pe-16 dark:bg-white/10 dark:hover:bg-white/15"
                        aria-label="Search"
                    >
                        <span
                            class="absolute inset-y-0 start-0 flex items-center ps-3 text-zinc-500 dark:text-white/70"
                        >
                            <Icon name="magnifying-glass" variant="mini" />
                        </span>
                        <span class="hidden flex-1 text-start font-medium text-zinc-600 lg:block dark:text-white/70"
                            >Search...</span
                        >
                        <span
                            class="absolute inset-y-0 end-0 hidden items-center pe-4 text-xs text-zinc-600 lg:flex dark:text-white/70"
                            >{{ commandKey('K') }}</span
                        >
                    </button>
                </ModalTrigger>
                <Dropdown position="bottom" align="end">
                    <template #trigger>
                        <Profile size="sm" class="shrink-0" :name="user.name" :avatar="user.photo_url" />
                    </template>
                    <Menu class="max-w-56">
                        <div class="px-2 py-1.5">
                            <Text size="sm">Signed in as</Text>
                            <Heading class="truncate">{{ user.email }}</Heading>
                        </div>
                        <MenuSeparator />
                        <MenuItem icon="user" icon-variant="outline" href="/admin/account">Account</MenuItem>
                        <MenuItem icon="information-circle" icon-variant="outline" href="/admin/help">Help</MenuItem>
                        <MenuItem icon="command-line" icon-variant="outline" @select="modal('shortcuts').show()">
                            Keyboard shortcuts
                        </MenuItem>
                        <MenuSeparator />
                        <MenuItem icon="arrow-right-start-on-rectangle" icon-variant="outline" @select="logout">
                            Log out
                        </MenuItem>
                    </Menu>
                </Dropdown>
            </Header>
            <Main :aria-label="props.title">
                <slot />
            </Main>
        </div>
    </div>
</template>
