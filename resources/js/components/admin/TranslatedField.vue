<script setup lang="ts">
import { usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { translatedText } from '@/components/admin/blocks/fields';
import LanguageButton from '@/components/admin/LanguageButton.vue';
import { Field, FieldError, Label, Text } from '@/components/ui';
import { provideField } from '@/lib/field';
import { languageName, plainText } from '@/lib/languages';
import { isMissing } from '@/lib/missing-texts';

const props = defineProps<{
    label: string;
    badge?: string;
    locale: string;
    multiLocale: boolean;
    note?: string;
    error?: string;
    texts?: unknown;
}>();

defineEmits<{ switchLocale: [] }>();

const page = usePage<{ default_locale: string }>();
const original = computed(() => {
    const source = page.props.default_locale;
    const text = props.multiLocale && props.locale !== source ? plainText(translatedText(props.texts, source)) : '';

    return text === '' ? null : { language: languageName(source), locale: source, text };
});

const untranslated = computed(() => isMissing(props.texts, page.props.default_locale, props.locale));

const { id, labelId, errorId } = provideField(() => props.error);
</script>

<template>
    <Field :data-untranslated="untranslated || undefined">
        <div class="flex items-center gap-3">
            <Label :id="labelId" :for="id" :badge="badge">{{ label }}</Label>
            <LanguageButton v-if="multiLocale" :locale="locale" inset="top bottom" @change="$emit('switchLocale')" />
            <Text v-if="note" size="sm" class="ml-auto">{{ note }}</Text>
        </div>
        <Text v-if="original" size="sm" class="line-clamp-3" data-original
            >{{ original.language }}: <span :lang="original.locale">{{ original.text }}</span></Text
        >
        <slot />
        <FieldError :id="errorId" :message="error" />
    </Field>
</template>
