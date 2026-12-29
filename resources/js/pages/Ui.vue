<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { ref } from 'vue';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
    Avatar,
    Badge,
    Button,
    Callout,
    Card,
    Chart,
    Checkbox,
    ColorPicker,
    DatePicker,
    Dropdown,
    Editor,
    Heading,
    Input,
    Menu,
    MenuItem,
    MenuRadio,
    MenuRadioGroup,
    MenuSeparator,
    Modal,
    ModalClose,
    Pillbox,
    PillboxOption,
    ModalTrigger,
    Radio,
    RadioGroup,
    Select,
    SelectOption,
    Separator,
    Subheading,
    Switch,
    Tab,
    TabGroup,
    TabPanel,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Tabs,
    Text,
    Textarea,
    ToastGroup,
    Tooltip,
    modal,
    toast,
    type DateRangeStrings,
    type Paginator,
} from '@/components/ui';

const name = ref('');
const email = ref('');
const notes = ref('');
const locale = ref('en');
const status = ref('draft');
const layout = ref('main');
const published = ref(true);
const terms = ref(false);
const menuSort = ref('newest');
const font = ref<string | null>('inter');
const tags = ref<string[]>(['news']);
const size = ref('md');
const tab = ref('redirects');
const sort = ref<{ column: string; direction: 'asc' | 'desc' }>({ column: 'title', direction: 'asc' });
const dark = ref(document.documentElement.classList.contains('dark'));

const body = ref(
    '<h2>Welcome</h2><p>Rich text with <strong>bold</strong>, <em>italic</em> and a <span data-badge data-badge-bg="#2563eb" data-badge-color="#ffffff" class="wire-badge">badge</span>.</p><ul><li>One</li><li>Two</li></ul>',
);
const categories = ref<string[]>(['news']);
const keywords = ref<string[]>(['laravel', 'rust']);
const publishOn = ref<string | null>(null);
const period = ref<DateRangeStrings | null>(null);
const moveDay = ref<string | null>('2026-12-15');
const backgroundColor = ref<string | null>(null);
const accentColor = ref<string | null>('#0ea5e9');
const membersOnly = ref(false);
const pageStatus = ref('published');
const timeseries = Array.from({ length: 30 }, (_, index) => {
    const date = new Date(2026, 10, 8 + index);

    return {
        date: `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`,
        users: Math.round(40 + 30 * Math.sin(index / 4) + (index % 7 === 0 ? 45 : 0) + index * 1.5),
    };
});

const fonts = ['Inter', 'Fraunces', 'Instrument Sans', 'Lora', 'Source Serif', 'Work Sans'];

const rows = [
    { title: 'Home', slug: '/', status: 'Published', updated: '2 hours ago', views: 1284 },
    { title: 'About us', slug: '/about', status: 'Published', updated: 'Yesterday', views: 412 },
    { title: 'Pricing', slug: '/pricing', status: 'Draft', updated: '3 days ago', views: 0 },
    { title: 'Contact', slug: '/contact', status: 'Scheduled', updated: 'Last week', views: 96 },
];

const paginator: Paginator = {
    current_page: 2,
    data: [],
    from: 16,
    to: 30,
    total: 45,
    last_page: 3,
    per_page: 15,
    prev_page_url: '/ui?page=1',
    next_page_url: '/ui?page=3',
    links: [
        { url: '/ui?page=1', label: 'Previous', active: false },
        { url: '/ui?page=1', label: '1', active: false },
        { url: '/ui?page=2', label: '2', active: true },
        { url: '/ui?page=3', label: '3', active: false },
        { url: '/ui?page=3', label: 'Next', active: false },
    ],
};

function sortBy(column: string) {
    sort.value =
        sort.value.column === column
            ? { column, direction: sort.value.direction === 'asc' ? 'desc' : 'asc' }
            : { column, direction: 'asc' };
}

function toggleDark() {
    dark.value = !dark.value;
    document.documentElement.classList.toggle('dark', dark.value);
}
</script>

<template>
    <Head title="Components" />
    <ToastGroup />

    <div class="mx-auto grid max-w-4xl gap-10 px-6 py-12">
        <div class="flex items-center gap-4">
            <Heading size="xl" :level="2">Components</Heading>
            <div class="flex-1" />
            <Button variant="ghost" :icon="dark ? 'sun' : 'moon'" square @click="toggleDark" />
        </div>

        <section class="grid gap-4">
            <Subheading>Buttons</Subheading>
            <div class="flex flex-wrap items-center gap-3">
                <Button variant="primary">Primary</Button>
                <Button>Outline</Button>
                <Button variant="filled">Filled</Button>
                <Button variant="ghost">Ghost</Button>
                <Button variant="subtle">Subtle</Button>
                <Button variant="danger">Danger</Button>
                <Button variant="primary" icon="plus">With icon</Button>
                <Button icon-trailing="arrow-right">Trailing</Button>
                <Button icon="pencil-square" square tooltip="Edit" />
                <Button variant="primary" loading>Saving</Button>
                <Button disabled>Disabled</Button>
            </div>
            <div class="flex flex-wrap items-center gap-3">
                <Button size="sm" variant="primary">Small</Button>
                <Button size="sm">Small</Button>
                <Button size="xs" variant="primary">Tiny</Button>
                <Button size="xs">Tiny</Button>
                <Button href="/" variant="subtle" icon="arrow-left">Back home</Button>
            </div>
        </section>

        <section class="grid gap-4">
            <Subheading>Badges and avatars</Subheading>
            <div class="flex flex-wrap items-center gap-2">
                <Badge>Zinc</Badge>
                <Badge color="green">Published</Badge>
                <Badge color="amber">Scheduled</Badge>
                <Badge color="red">Rejected</Badge>
                <Badge color="blue" icon="sparkles">New</Badge>
                <Badge color="purple" variant="pill" size="sm">Pill</Badge>
                <Badge color="zinc" as="button">Clickable</Badge>
            </div>
            <div class="flex flex-wrap items-center gap-3">
                <Avatar name="Razvan Iacob" size="xs" />
                <Avatar name="Razvan Iacob" size="sm" />
                <Avatar name="Razvan Iacob" />
                <Avatar name="Razvan Iacob" size="lg" />
                <Avatar initials="WU" size="xl" />
            </div>
        </section>

        <section class="grid gap-4">
            <Subheading>Callouts</Subheading>
            <Callout heading="Draft saved" text="Your changes are stored locally until you publish." />
            <Callout variant="success" heading="Published" text="The page is live at /about." />
            <Callout variant="warning" text="Two translations are missing." inline />
            <Callout variant="danger" heading="Update failed">
                The server returned an error while installing version 0.9.7.
                <template #actions>
                    <Button size="sm">Retry</Button>
                    <Button size="sm" variant="ghost">View log</Button>
                </template>
            </Callout>
        </section>

        <section class="grid gap-4">
            <Subheading>Form fields</Subheading>
            <Card>
                <div class="grid gap-6">
                    <div class="grid gap-6 sm:grid-cols-2">
                        <Input v-model="name" label="Name" placeholder="Jane Doe" required />
                        <Input v-model="email" label="Email" type="email" icon="envelope" badge="Required" clearable />
                        <Input label="Password" type="password" viewable description="At least 12 characters." />
                        <Input label="API key" model-value="wu_live_1234" readonly copyable />
                        <Input label="Slug" model-value="about-us" error="This slug is already taken." />
                        <Select v-model="locale" label="Locale" placeholder="Pick a locale">
                            <option value="en">English</option>
                            <option value="ro">Romanian</option>
                            <option value="fr">French</option>
                        </Select>
                    </div>
                    <Textarea v-model="notes" label="Notes" placeholder="Internal notes" :rows="3" />
                    <RadioGroup
                        v-model="status"
                        label="Status"
                        description="Only published pages are visible to visitors."
                    >
                        <Radio value="draft" label="Draft" description="Hidden from visitors." />
                        <Radio value="published" label="Published" />
                        <Radio value="scheduled" label="Scheduled" />
                    </RadioGroup>
                    <RadioGroup v-model="layout" label="Placement" variant="segmented" size="sm">
                        <Radio value="main" label="Main" icon="document-text" />
                        <Radio value="sidebar" label="Sidebar" icon="bars-3" />
                        <Radio value="hidden" label="Hidden" icon="eye-slash" />
                    </RadioGroup>
                    <Switch
                        v-model="published"
                        label="Published"
                        description="Visible on the public site."
                        align="left"
                    />
                    <Checkbox v-model="terms" label="I agree to the terms" description="You can change this later." />
                    <div class="flex gap-3">
                        <Button
                            variant="primary"
                            @click="toast({ heading: 'Saved', text: 'Your changes are live.', variant: 'success' })"
                            >Save</Button
                        >
                        <Button @click="toast({ text: 'Something went wrong.', variant: 'danger' })">Fail</Button>
                        <Button
                            variant="ghost"
                            @click="toast({ text: 'Two translations are missing.', variant: 'warning' })"
                            >Warn</Button
                        >
                    </div>
                </div>
            </Card>
        </section>

        <section class="grid gap-4">
            <Subheading>Listbox selects</Subheading>
            <Card>
                <div class="grid gap-6 sm:grid-cols-2">
                    <Select
                        v-model="font"
                        variant="listbox"
                        label="Heading font"
                        placeholder="Pick a font"
                        searchable
                        clearable
                    >
                        <SelectOption v-for="name in fonts" :key="name" :value="name.toLowerCase()">{{
                            name
                        }}</SelectOption>
                    </Select>
                    <Select
                        v-model="tags"
                        variant="listbox"
                        label="Categories"
                        placeholder="Pick categories"
                        multiple
                        indicator="checkbox"
                    >
                        <SelectOption value="news" icon="newspaper">News</SelectOption>
                        <SelectOption value="events" icon="calendar">Events</SelectOption>
                        <SelectOption value="guides" icon="book-open">Guides</SelectOption>
                        <SelectOption value="archive" icon="archive-box" disabled>Archive</SelectOption>
                    </Select>
                    <Select v-model="size" variant="listbox" label="Navigation size" size="sm">
                        <SelectOption value="sm">Small</SelectOption>
                        <SelectOption value="md">Medium</SelectOption>
                        <SelectOption value="lg">Large</SelectOption>
                    </Select>
                    <Select variant="listbox" label="Disabled" placeholder="Not available" disabled>
                        <SelectOption value="x">Nothing</SelectOption>
                    </Select>
                </div>
            </Card>
            <Text variant="subtle" size="sm"
                >Font {{ font ?? 'none' }}, categories {{ tags.join(', ') || 'none' }}, size {{ size }}.</Text
            >
        </section>

        <section class="grid gap-4">
            <Subheading>Tabs</Subheading>
            <TabGroup v-model="tab">
                <Tabs>
                    <Tab name="redirects" icon="arrow-uturn-right">Redirects</Tab>
                    <Tab name="not-found" icon="exclamation-circle">Not found</Tab>
                    <Tab name="disabled" disabled>Disabled</Tab>
                </Tabs>
                <TabPanel name="redirects"><Text>Rules that send old URLs to new ones.</Text></TabPanel>
                <TabPanel name="not-found"><Text>Pages visitors asked for that do not exist.</Text></TabPanel>
            </TabGroup>
            <TabGroup>
                <Tabs variant="segmented" size="sm">
                    <Tab name="new">New block</Tab>
                    <Tab name="copy">From another page</Tab>
                </Tabs>
                <TabPanel name="new"><Text size="sm">Pick a block type.</Text></TabPanel>
                <TabPanel name="copy"><Text size="sm">Pick a page to copy from.</Text></TabPanel>
            </TabGroup>
            <TabGroup>
                <Tabs variant="pills" scrollable>
                    <Tab name="all">All</Tab>
                    <Tab name="pages">Pages</Tab>
                    <Tab name="records">Records</Tab>
                    <Tab name="media">Media</Tab>
                </Tabs>
            </TabGroup>
        </section>

        <section class="grid gap-4">
            <Subheading>Table</Subheading>
            <Table :paginate="paginator">
                <TableColumns>
                    <TableColumn
                        sortable
                        :sorted="sort.column === 'title'"
                        :direction="sort.direction"
                        @sort="sortBy('title')"
                        >Title</TableColumn
                    >
                    <TableColumn>Slug</TableColumn>
                    <TableColumn>Status</TableColumn>
                    <TableColumn
                        sortable
                        :sorted="sort.column === 'updated'"
                        :direction="sort.direction"
                        @sort="sortBy('updated')"
                        >Updated</TableColumn
                    >
                    <TableColumn
                        align="end"
                        sortable
                        :sorted="sort.column === 'views'"
                        :direction="sort.direction"
                        @sort="sortBy('views')"
                        >Views</TableColumn
                    >
                    <TableColumn class="w-10" />
                </TableColumns>
                <TableRows>
                    <TableRow v-for="row in rows" :key="row.slug">
                        <TableCell variant="strong">{{ row.title }}</TableCell>
                        <TableCell class="font-mono text-xs">{{ row.slug }}</TableCell>
                        <TableCell>
                            <Badge
                                :color="
                                    row.status === 'Published' ? 'green' : row.status === 'Draft' ? 'zinc' : 'amber'
                                "
                                size="sm"
                                >{{ row.status }}</Badge
                            >
                        </TableCell>
                        <TableCell class="whitespace-nowrap">{{ row.updated }}</TableCell>
                        <TableCell align="end" class="tabular-nums">{{ row.views }}</TableCell>
                        <TableCell align="end"
                            ><Button size="xs" variant="ghost" icon="ellipsis-horizontal" square
                        /></TableCell>
                    </TableRow>
                </TableRows>
            </Table>
            <Text variant="subtle" size="sm">Sorted by {{ sort.column }} {{ sort.direction }}.</Text>
        </section>

        <section class="grid gap-4">
            <Subheading>Editor</Subheading>
            <Card>
                <div class="grid gap-6">
                    <Editor
                        v-model="body"
                        label="Body"
                        description="Paste cleaning keeps paragraphs, headings, lists and links only."
                        placeholder="Write something…"
                    />
                    <Editor
                        label="Excerpt"
                        toolbar="bold italic underline | link ~ undo redo"
                        placeholder="A short summary"
                        min-height="min-h-20"
                    />
                </div>
            </Card>
            <Text variant="subtle" size="sm" class="truncate">{{ body }}</Text>
        </section>

        <section class="grid gap-4">
            <Subheading>Pillbox</Subheading>
            <Card>
                <div class="grid gap-6 sm:grid-cols-2">
                    <Pillbox v-model="categories" label="Categories" placeholder="Choose options…">
                        <PillboxOption value="news">News</PillboxOption>
                        <PillboxOption value="events">Events</PillboxOption>
                        <PillboxOption value="guides">Guides</PillboxOption>
                        <PillboxOption value="archive">Archive</PillboxOption>
                    </Pillbox>
                    <Pillbox
                        v-model="keywords"
                        variant="combobox"
                        label="Tags"
                        placeholder="Type a tag…"
                        creatable
                        description="Pick an existing tag or type a new one and press Enter."
                    >
                        <PillboxOption
                            v-for="tag in ['laravel', 'rust', 'vue', 'inertia', 'tailwind']"
                            :key="tag"
                            :value="tag"
                            >{{ tag }}</PillboxOption
                        >
                    </Pillbox>
                </div>
            </Card>
            <Text variant="subtle" size="sm"
                >Categories {{ categories.join(', ') || 'none' }}; tags {{ keywords.join(', ') || 'none' }}.</Text
            >
        </section>

        <section class="grid gap-4">
            <Subheading>Date picker</Subheading>
            <Card>
                <div class="grid gap-6 sm:grid-cols-2">
                    <DatePicker v-model="publishOn" label="Publish on" selectable-header with-today clearable />
                    <DatePicker v-model="moveDay" label="Day" min="2026-12-01" size="sm" />
                    <DatePicker
                        v-model="period"
                        mode="range"
                        label="Period"
                        presets="today yesterday thisWeek last7Days thisMonth last30Days last3Months last6Months yearToDate allTime"
                        :months="2"
                        clearable
                        class="sm:col-span-2"
                    />
                </div>
            </Card>
            <Text variant="subtle" size="sm"
                >Publish on {{ publishOn ?? 'unset' }}; day {{ moveDay ?? 'unset' }}; period
                {{ period ? `${period.start} to ${period.end}` : 'unset' }}.</Text
            >
        </section>

        <section class="grid gap-4">
            <Subheading>Color picker</Subheading>
            <Card>
                <div class="grid gap-6 sm:grid-cols-2">
                    <ColorPicker v-model="backgroundColor" label="Background color" placeholder="Theme" clearable />
                    <ColorPicker
                        v-model="accentColor"
                        label="Accent"
                        copyable
                        size="sm"
                        :swatches="['#0ea5e9', '#2563eb', '#7c3aed', '#db2777', '#16a34a']"
                    />
                </div>
            </Card>
            <Text variant="subtle" size="sm"
                >Background {{ backgroundColor ?? 'theme' }}; accent {{ accentColor ?? 'unset' }}.</Text
            >
        </section>

        <section class="grid gap-4">
            <Subheading>Accordion</Subheading>
            <Card>
                <Accordion transition>
                    <AccordionItem expanded>
                        <AccordionHeading>
                            <div class="flex items-center justify-between">
                                Status
                                <Text class="text-green-600 dark:text-green-400">Published</Text>
                            </div>
                        </AccordionHeading>
                        <AccordionContent class="mt-3">
                            <Select v-model="pageStatus" variant="listbox" placeholder="Choose status">
                                <SelectOption value="published">Published</SelectOption>
                                <SelectOption value="draft">Draft</SelectOption>
                                <SelectOption value="private">Private</SelectOption>
                            </Select>
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem>
                        <AccordionHeading>
                            <div class="flex items-center justify-between">
                                Members only
                                <Text>{{ membersOnly ? 'Yes' : 'No' }}</Text>
                            </div>
                        </AccordionHeading>
                        <AccordionContent class="mt-3">
                            <Switch
                                v-model="membersOnly"
                                label="Require visitors to sign in to view this page."
                                align="left"
                            />
                        </AccordionContent>
                    </AccordionItem>
                    <AccordionItem heading="Languages" disabled>Only one locale is active.</AccordionItem>
                </Accordion>
            </Card>
            <Card>
                <Accordion exclusive variant="reverse">
                    <AccordionItem heading="How do I publish a page?"
                        >Set the status to Published and save.</AccordionItem
                    >
                    <AccordionItem heading="Can I schedule a page?"
                        >Yes, pick a future date next to the status.</AccordionItem
                    >
                    <AccordionItem heading="Where are revisions?">Open History from the page editor.</AccordionItem>
                </Accordion>
            </Card>
        </section>

        <section class="grid gap-4">
            <Subheading>Chart</Subheading>
            <Card class="space-y-4">
                <Heading size="lg">Users over time</Heading>
                <Chart :value="timeseries" x="date" y="users" label="Users" class="aspect-[3/1] text-sky-500" />
            </Card>
        </section>

        <section class="grid gap-4">
            <Subheading>Overlays</Subheading>
            <div class="flex flex-wrap items-center gap-3">
                <ModalTrigger name="confirm-delete">
                    <Button variant="danger" icon="trash">Delete page</Button>
                </ModalTrigger>
                <Button @click="modal('edit-page').show()">Open flyout</Button>
                <Dropdown>
                    <template #trigger>
                        <Button icon-trailing="chevron-down">Options</Button>
                    </template>
                    <Menu>
                        <MenuItem icon="pencil-square">Edit</MenuItem>
                        <MenuItem icon="document-duplicate">Duplicate</MenuItem>
                        <MenuItem icon="arrow-top-right-on-square" href="/" external>Open site</MenuItem>
                        <MenuSeparator />
                        <MenuRadioGroup v-model="menuSort" heading="Sort by">
                            <MenuRadio value="newest">Newest</MenuRadio>
                            <MenuRadio value="title">Title</MenuRadio>
                        </MenuRadioGroup>
                        <MenuSeparator />
                        <MenuItem icon="trash" variant="danger" @select="modal('confirm-delete').show()"
                            >Delete</MenuItem
                        >
                    </Menu>
                </Dropdown>
                <Tooltip content="Tooltips wrap anything">
                    <Badge color="sky">Hover me</Badge>
                </Tooltip>
            </div>
            <Text variant="subtle" size="sm">Sorted by {{ menuSort }}.</Text>
        </section>

        <Separator text="Typography" />

        <section class="grid gap-3">
            <Heading size="xl">Heading xl</Heading>
            <Heading size="lg">Heading lg</Heading>
            <Heading>Heading base</Heading>
            <Subheading>Subheading</Subheading>
            <Text>Body text in the default tone.</Text>
            <Text variant="subtle">Subtle text for descriptions.</Text>
            <Text variant="strong">Strong text for emphasis.</Text>
            <Text size="sm">Small text.</Text>
            <Text size="xs">Extra small text.</Text>
        </section>

        <Modal
            name="confirm-delete"
            heading="Delete page?"
            description="This removes the page and all its translations."
            class="sm:max-w-md"
        >
            <div class="mt-2 flex justify-end gap-3">
                <ModalClose>
                    <Button variant="ghost">Cancel</Button>
                </ModalClose>
                <Button
                    variant="danger"
                    @click="
                        modal('confirm-delete').close();
                        toast({ text: 'Page deleted.', variant: 'success' });
                    "
                    >Delete</Button
                >
            </div>
        </Modal>

        <Modal name="edit-page" variant="flyout" heading="Edit page" description="Changes are saved as a draft.">
            <div class="grid gap-6">
                <Input label="Title" placeholder="About us" />
                <Textarea label="Excerpt" :rows="4" />
                <div class="flex gap-3">
                    <Button variant="primary" @click="modal('edit-page').close()">Save</Button>
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                </div>
            </div>
        </Modal>
    </div>
</template>
