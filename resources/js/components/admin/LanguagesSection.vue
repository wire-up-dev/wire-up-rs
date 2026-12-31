<script setup lang="ts">
import { computed, nextTick } from 'vue';
import { AccordionContent, AccordionHeading, AccordionItem, Button, Checkbox, Text } from '@/components/ui';
import { fields } from '@/lib/field';
import { hasText, isMissing, type TextGroup } from '@/lib/missing-texts';

const props = defineProps<{
    locales: { code: string; name: string }[];
    defaultLocale: string;
    groups: TextGroup[];
    error?: string;
}>();

const published = defineModel<string[]>({ required: true });
const locale = defineModel<string>('locale', { required: true });

const missing = computed(() => {
    const texts = props.groups.flatMap((group) => group.texts);

    return Object.fromEntries(
        props.locales.map(({ code }) => [
            code,
            texts.filter((found) => isMissing(found.texts, props.defaultLocale, code)).length,
        ]),
    );
});
const translatable = computed(() =>
    props.groups.some((group) => group.texts.some((found) => hasText(found.texts, props.defaultLocale))),
);

let last: HTMLElement | null = null;

const groupOf = (field: Element): string =>
    field.closest<HTMLElement>('[data-text-group]')?.dataset.textGroup ?? props.groups[0]?.key ?? '';

const untranslated = (group: TextGroup): HTMLElement[] =>
    [...document.querySelectorAll<HTMLElement>('main form [data-untranslated]')].filter(
        (field) => groupOf(field) === group.key,
    );

async function open(group: TextGroup, code: string): Promise<void> {
    group.open?.();
    await nextTick();

    const inside = new Set(
        group.texts
            .filter((found) => isMissing(found.texts, props.defaultLocale, code))
            .flatMap((found) => found.inside),
    );
    const card = document.querySelector(`[data-text-group="${group.key}"]`);

    card?.querySelectorAll<HTMLElement>('[data-item-toggle][aria-expanded="false"]').forEach((toggle) => {
        if (inside.has(toggle.dataset.itemToggle ?? '')) {
            toggle.click();
        }
    });
    await nextTick();
}

async function next(code: string): Promise<void> {
    if (locale.value !== code || !last?.isConnected) {
        last = null;
    }

    locale.value = code;
    await nextTick();

    const current = last ? groupOf(last) : props.groups[0]?.key;
    const start = Math.max(
        props.groups.findIndex((group) => group.key === current),
        0,
    );

    for (let step = 0; step <= props.groups.length; step++) {
        const group = props.groups[(start + step) % props.groups.length];

        if (!group?.texts.some((found) => isMissing(found.texts, props.defaultLocale, code))) {
            continue;
        }

        await open(group, code);

        const after = step === 0 ? last : null;
        const field = untranslated(group).find(
            (candidate) =>
                !after || (after.compareDocumentPosition(candidate) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
        );

        if (field) {
            last = field;
            field.scrollIntoView({ block: 'center' });
            field.querySelector<HTMLElement>(fields)?.focus({ preventScroll: true });

            return;
        }
    }
}

const missingLabel = (count: number): string => (count === 1 ? '1 text missing' : `${count} texts missing`);
</script>

<template>
    <AccordionItem :expanded="Boolean(error) || locale !== defaultLocale">
        <AccordionHeading>
            <div class="flex flex-1 items-center justify-between">
                Languages
                <Text>{{ published.length }} Live</Text>
            </div>
        </AccordionHeading>
        <AccordionContent class="mt-3 flex max-h-40 flex-col gap-3 overflow-y-auto">
            <div
                v-for="option in locales"
                :key="option.code"
                class="flex items-center justify-between gap-3"
                :data-language="option.code"
            >
                <Checkbox
                    v-model="published"
                    :value="option.code"
                    :label="option.name"
                    :disabled="published.length === 1 && published.includes(option.code)"
                />
                <template v-if="option.code !== defaultLocale && translatable">
                    <Button
                        v-if="missing[option.code]"
                        type="button"
                        size="xs"
                        variant="ghost"
                        icon-trailing="chevron-right"
                        class="touch-target relative shrink-0"
                        :aria-label="`${missingLabel(missing[option.code] ?? 0)} in ${option.name}. Go to the next one`"
                        @click="next(option.code)"
                        >{{ missingLabel(missing[option.code] ?? 0) }}</Button
                    >
                    <Text v-else size="sm" class="shrink-0 px-2">{{
                        published.includes(option.code) ? 'Translated' : 'Translated, turned off'
                    }}</Text>
                </template>
            </div>
            <Text v-if="error" size="sm" class="text-red-700 dark:text-red-300">{{ error }}</Text>
        </AccordionContent>
    </AccordionItem>
</template>
