<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, reactive, ref } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { containsWords } from '@/lib/words';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
    Breadcrumbs,
    BreadcrumbsItem,
    Callout,
    Card,
    Heading,
    Input,
    Select,
    SelectOption,
    Separator,
    Switch,
    Text,
    Textarea,
} from '@/components/ui';

const props = defineProps<{
    catalog: { group: string; strings: string[] }[];
    locales: { code: string; name: string }[];
    translations: Record<string, Record<string, string>>;
    built_in: Record<string, Record<string, string>>;
    can_edit: boolean;
}>();

const locale = ref(props.locales[0]?.code ?? '');
const hideTranslated = ref(false);
const onlyChanged = ref(false);
const search = ref('');
const editing = ref<string | null>(null);
const drafts = reactive<Record<string, Record<string, string>>>(
    Object.fromEntries(props.locales.map(({ code }) => [code, { ...props.translations[code] }])),
);

const localeName = computed(() => props.locales.find((option) => option.code === locale.value)?.name ?? locale.value);
const current = computed(() => drafts[locale.value] ?? {});
const builtIn = computed(() => props.built_in[locale.value] ?? {});
const isUntranslated = (string: string): boolean =>
    (current.value[string] ?? '').trim() === '' && builtIn.value[string] === undefined;

const rewording = computed(() => /^en\b/.test(locale.value));

const allStrings = computed(() => props.catalog.flatMap((group) => group.strings));
const untranslated = computed(() => allStrings.value.filter(isUntranslated).length);

function isListed(string: string): boolean {
    if (
        rewording.value ? onlyChanged.value && isUntranslated(string) : hideTranslated.value && !isUntranslated(string)
    ) {
        return false;
    }

    return containsWords(
        `${string} ${current.value[string] ?? ''} ${builtIn.value[string] ?? ''}`,
        search.value.trim(),
    );
}

const rows = computed(() =>
    props.catalog
        .map((group) => ({
            group: group.group,
            strings: group.strings.filter((string) => string === editing.value || isListed(string)),
        }))
        .filter((group) => group.strings.length > 0),
);

const filtering = computed(
    () => search.value.trim() !== '' || (rewording.value ? onlyChanged.value : hideTranslated.value),
);
const opened = ref(props.catalog.slice(0, 1).map((group) => group.group));
const open = computed({
    get: () => (filtering.value ? rows.value.map((group) => group.group) : opened.value),
    set: (groups: string[]) => {
        if (!filtering.value) {
            opened.value = groups;
        }
    },
});

function countIn(name: string): string {
    const strings = props.catalog.find((group) => group.group === name)?.strings ?? [];
    const left = strings.filter(isUntranslated).length;

    if (rewording.value) {
        return left === strings.length ? `${strings.length}` : `${strings.length - left} of ${strings.length} changed`;
    }

    return left === 0 ? 'All translated' : `${left} of ${strings.length} left`;
}

const original = ref('');

const codesIn = (text: string): string[] => [...new Set(text.match(/(?<!\w):[a-z_]+/gi) ?? [])];

function missingCodes(string: string): string[] {
    const text = (current.value[string] ?? '').trim();

    return text === '' ? [] : codesIn(string).filter((code) => !codesIn(text).includes(code));
}

const list = new Intl.ListFormat('en');

function clear(): void {
    search.value = '';
    onlyChanged.value = false;
    hideTranslated.value = false;
}

function grow(event: Event): void {
    const element = event.target as HTMLTextAreaElement;
    element.style.height = 'auto';
    element.style.height = `${element.scrollHeight}px`;
}

function remember(event: Event, string: string): void {
    editing.value = string;
    original.value = (event.target as HTMLTextAreaElement).value;
    grow(event);
}

function save(string: string): void {
    editing.value = null;
    const value = (current.value[string] ?? '').trim();

    if (!props.can_edit || value === original.value.trim()) {
        return;
    }

    (drafts[locale.value] ??= {})[string] = value;

    router.put(
        '/admin/settings/translations',
        { locale: locale.value, string, value },
        { preserveScroll: true, preserveState: true },
    );
}

const vGrow = {
    mounted: (element: HTMLElement) => {
        const textarea = element.querySelector('textarea');

        if (textarea) {
            textarea.style.height = 'auto';
            textarea.style.height = `${textarea.scrollHeight}px`;
        }
    },
};
</script>

<template>
    <AdminLayout title="Translations">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Translations</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid grid-cols-1 gap-10 md:grid-cols-5">
            <div class="grid min-w-0 content-start gap-10 md:col-span-3">
                <Accordion v-if="rows.length > 0" v-model="open">
                    <AccordionItem v-for="group in rows" :key="`${locale}-${group.group}`" :value="group.group">
                        <AccordionHeading class="text-base"
                            >{{ group.group }}
                            <span class="ms-2 text-sm font-normal text-zinc-500 dark:text-zinc-300">{{
                                countIn(group.group)
                            }}</span></AccordionHeading
                        >
                        <AccordionContent class="grid gap-6 pt-4">
                            <div v-for="string in group.strings" :key="`${locale}-${string}`" class="grid gap-2">
                                <Textarea
                                    v-model="current[string]"
                                    v-grow
                                    :label="string"
                                    :rows="1"
                                    resize="none"
                                    :readonly="!can_edit"
                                    :placeholder="
                                        builtIn[string] ??
                                        (rewording
                                            ? 'Write your own wording here'
                                            : `Write the ${localeName} translation here`)
                                    "
                                    style="overflow: hidden"
                                    @input="grow"
                                    @focus="remember($event, string)"
                                    @blur="save(string)"
                                />
                                <Text
                                    v-if="missingCodes(string).length > 0"
                                    size="sm"
                                    class="text-amber-700 dark:text-amber-400"
                                    >Your text is missing {{ list.format(missingCodes(string)) }}.</Text
                                >
                                <Text v-else-if="codesIn(string).length > 0" size="sm"
                                    >Keep {{ list.format(codesIn(string)) }} in your text.</Text
                                >
                            </div>
                        </AccordionContent>
                    </AccordionItem>
                </Accordion>

                <EmptyState
                    v-if="rows.length === 0 && (search.trim() !== '' || rewording)"
                    icon="magnifying-glass"
                    :heading="search.trim() === '' ? 'Nothing changed yet' : 'No phrases found'"
                    :level="2"
                    filtered
                    @clear="clear"
                />
                <Callout
                    v-else-if="rows.length === 0"
                    icon="check-circle"
                    variant="success"
                    heading="All done"
                    text="Everything is translated for this language."
                />
            </div>

            <div class="order-first md:order-none md:col-span-2" data-side-card>
                <Card class="flex flex-col gap-6 md:sticky md:top-24">
                    <Select v-if="locales.length > 1" v-model="locale" variant="listbox" label="Language">
                        <SelectOption
                            v-for="option in locales"
                            :key="option.code"
                            :value="option.code"
                            :label="option.name"
                        />
                    </Select>

                    <Text v-if="rewording"
                        >These are the words your site shows around your content. Fill one in to replace it, or leave it
                        empty to keep it.</Text
                    >

                    <Text>Your site replaces codes such as :date with the real value, for example Dec 23, 2026.</Text>

                    <Input
                        v-model="search"
                        aria-label="Search phrases"
                        icon="magnifying-glass"
                        placeholder="Search phrases…"
                        clearable
                    />

                    <Switch v-if="rewording" v-model="onlyChanged" label="Only show changed" align="left" />
                    <template v-if="!rewording">
                        <Switch v-model="hideTranslated" label="Hide translated" align="left" />

                        <Separator />

                        <div>
                            <Heading size="xl">{{ untranslated }}</Heading>
                            <Text>left to translate</Text>
                            <Text variant="subtle" class="mt-1"
                                >{{ allStrings.length - untranslated }} of {{ allStrings.length }} done</Text
                            >
                        </div>
                    </template>
                </Card>
            </div>
        </div>
    </AdminLayout>
</template>
