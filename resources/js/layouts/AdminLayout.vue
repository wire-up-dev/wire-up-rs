<script setup lang="ts">
import { Head, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import logoDark from '@/../images/logo-icon-dark.svg';
import logoLight from '@/../images/logo-icon-light.svg';
import AdminSearch from '@/components/admin/AdminSearch.vue';
import { matchesQuery, type SearchGroup, type SearchItem } from '@/components/admin/search';
import {
    Dropdown,
    Header,
    Heading,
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
    ToastGroup,
    type IconName,
} from '@/components/ui';

const props = defineProps<{ title?: string }>();

const page = usePage();

interface NavItem {
    label: string;
    icon: IconName;
    href: string;
    badge?: number | string | null;
    keywords?: string;
}

const user = { name: 'Razvan Iacob', email: 'razvan@example.com', initials: 'RI', avatar: null };

const navigation: NavItem[] = [
    { label: 'Dashboard', icon: 'squares-2x2', href: '/admin', keywords: 'home overview start' },
    { label: 'Inbox', icon: 'inbox', href: '/admin/inbox', badge: 3, keywords: 'messages contact form submissions' },
    { label: 'Orders', icon: 'shopping-bag', href: '/admin/orders', keywords: 'shop sales purchases stripe' },
    { label: 'Bookings', icon: 'calendar-days', href: '/admin/bookings', keywords: 'appointments calendar schedule' },
    { label: 'Users', icon: 'users', href: '/admin/users', keywords: 'accounts members staff people' },
    { label: 'Pages', icon: 'cursor-arrow-ripple', href: '/admin/pages', keywords: 'content blocks' },
    { label: 'Posts', icon: 'rectangle-stack', href: '/admin/records/posts', keywords: 'records content' },
    { label: 'Team', icon: 'rectangle-stack', href: '/admin/records/team', keywords: 'records content' },
    { label: 'Categories', icon: 'tag', href: '/admin/categories', keywords: 'taxonomy grouping tags' },
    { label: 'Media', icon: 'photo', href: '/admin/media', keywords: 'images files uploads' },
    {
        label: 'Redirects',
        icon: 'arrow-uturn-right',
        href: '/admin/redirects',
        keywords: 'redirect 301 302 not found 404',
    },
];

const settings: NavItem[] = [
    {
        label: 'General',
        icon: 'cog-6-tooth',
        href: '/admin/settings/general',
        keywords: 'homepage timezone contact email',
    },
    {
        label: 'Content types',
        icon: 'cog-6-tooth',
        href: '/admin/settings/content-types',
        keywords: 'records blueprint fields',
    },
    { label: 'Identity', icon: 'cog-6-tooth', href: '/admin/settings/identity', keywords: 'title tagline favicon seo' },
    { label: 'Design', icon: 'cog-6-tooth', href: '/admin/settings/design', keywords: 'theme colours fonts logo css' },
    { label: 'Menus', icon: 'cog-6-tooth', href: '/admin/settings/menus', keywords: 'navigation header footer links' },
    { label: 'Roles', icon: 'cog-6-tooth', href: '/admin/settings/roles', keywords: 'permissions access abilities' },
    {
        label: 'Activity',
        icon: 'cog-6-tooth',
        href: '/admin/settings/activity',
        keywords: 'log history audit sign-ins',
    },
    {
        label: 'Integrations',
        icon: 'cog-6-tooth',
        href: '/admin/settings/integrations',
        keywords: 'slack smtp pexels analytics api keys',
    },
    {
        label: 'Updates',
        icon: 'cog-6-tooth',
        href: '/admin/settings/updates',
        badge: 1,
        keywords: 'version upgrade release changelog',
    },
];

const account: NavItem[] = [
    { label: 'Your profile', icon: 'user-circle', href: '/admin/account/profile', keywords: 'name email avatar photo' },
    { label: 'Your password', icon: 'key', href: '/admin/account/password', keywords: 'change password security' },
    {
        label: 'Two-factor authentication',
        icon: 'lock-closed',
        href: '/admin/account/security',
        keywords: '2fa authenticator passkeys',
    },
    { label: 'Appearance', icon: 'swatch', href: '/admin/account/appearance', keywords: 'dark light theme mode' },
];

function isCurrent(href: string): boolean {
    const url = page.url.split('?')[0] ?? '';

    return href === '/admin' ? url === '/admin' : url === href || url.startsWith(`${href}/`);
}

const help: NavItem = {
    label: 'Help',
    icon: 'question-mark-circle',
    href: '/admin/help',
    keywords: 'docs documentation guide support',
};

function toSearchItems(items: NavItem[], description: string): SearchItem[] {
    return items.map((item) => ({
        label: item.label,
        icon: item.icon,
        url: item.href,
        keywords: item.keywords,
        description,
    }));
}

const destinations = computed<SearchItem[]>(() => [
    ...toSearchItems(navigation, ''),
    ...toSearchItems(settings, 'Settings'),
    ...toSearchItems(account, 'Account'),
    ...toSearchItems([help], ''),
]);

function search(query: string): SearchGroup[] {
    const items = destinations.value.filter((item) => query === '' || matchesQuery(item, query));

    return items.length ? [{ heading: 'Go to', items }] : [];
}
</script>

<template>
    <Head :title="props.title" />
    <ToastGroup />
    <AdminSearch :search="search" />

    <div class="flex min-h-screen bg-white dark:bg-zinc-800">
        <Sidebar class="border-r border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
            <SidebarHeader>
                <SidebarBrand name="Wire Up" href="/" :logo="logoLight" :logo-dark="logoDark" external />
                <SidebarCollapse />
            </SidebarHeader>
            <SidebarNav>
                <SidebarItem
                    v-for="item in navigation"
                    :key="item.href"
                    :icon="item.icon"
                    :href="item.href"
                    :current="isCurrent(item.href)"
                    :badge="item.badge"
                    :label="item.label"
                >
                    {{ item.label }}
                </SidebarItem>
                <SidebarGroup
                    heading="Settings"
                    icon="cog-6-tooth"
                    expandable
                    :expanded="false"
                    storage="wireup.sidebar.settings"
                >
                    <SidebarItem
                        v-for="item in settings"
                        :key="item.href"
                        :href="item.href"
                        :current="isCurrent(item.href)"
                        :badge="item.badge"
                        :label="item.label"
                    >
                        {{ item.label }}
                    </SidebarItem>
                </SidebarGroup>
            </SidebarNav>
            <Spacer />
            <Text size="xs" variant="subtle" class="px-2 group-data-[collapsed]/sidebar:lg:hidden">
                Made with <a href="https://wire-up.dev" target="_blank" class="underline">Wire Up</a> 0.1.0
            </Text>
        </Sidebar>

        <div class="flex min-w-0 flex-1 flex-col">
            <Header class="border-b border-zinc-200 bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900">
                <SidebarToggle />
                <slot name="header" />
                <Spacer />
                <ModalTrigger name="admin-search" shortcut="cmd.k">
                    <button
                        type="button"
                        class="inline-flex h-8 items-center gap-2 rounded-lg bg-zinc-800/5 px-2.5 text-sm text-zinc-500 hover:bg-zinc-800/10 lg:w-48 dark:bg-white/10 dark:text-zinc-400 dark:hover:bg-white/15"
                        aria-label="Search"
                    >
                        <span class="inline-flex"
                            ><svg class="size-4" viewBox="0 0 16 16" fill="currentColor">
                                <path
                                    fill-rule="evenodd"
                                    d="M9.965 11.026a5 5 0 1 1 1.06-1.06l2.755 2.754a.75.75 0 1 1-1.06 1.06l-2.755-2.754ZM10.5 7a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Z"
                                    clip-rule="evenodd"
                                /></svg
                        ></span>
                        <span class="hidden flex-1 text-left lg:inline">Search...</span>
                        <kbd
                            class="hidden rounded border border-zinc-300 px-1 font-sans text-[10px] text-zinc-400 lg:inline dark:border-white/20"
                            >⌘K</kbd
                        >
                    </button>
                </ModalTrigger>
                <Dropdown position="bottom" align="end">
                    <template #trigger>
                        <Profile size="sm" :name="user.name" :avatar="user.avatar" :initials="user.initials" />
                    </template>
                    <Menu class="max-w-56">
                        <div class="px-2 py-1.5">
                            <Text size="sm">Signed in as</Text>
                            <Heading class="truncate">{{ user.email }}</Heading>
                        </div>
                        <MenuSeparator />
                        <MenuItem icon="user" icon-variant="outline" href="/admin/account/profile">Account</MenuItem>
                        <MenuItem icon="information-circle" icon-variant="outline" href="/admin/help">Help</MenuItem>
                        <MenuSeparator />
                        <MenuItem icon="arrow-right-start-on-rectangle" icon-variant="outline">Log out</MenuItem>
                    </Menu>
                </Dropdown>
            </Header>
            <Main>
                <slot />
            </Main>
        </div>
    </div>
</template>
