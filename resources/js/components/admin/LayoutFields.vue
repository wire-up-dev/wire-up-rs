<script setup lang="ts">
import {
    Button,
    ColorPicker,
    Description,
    Field,
    FieldError,
    Heading,
    Label,
    Link,
    Modal,
    ModalClose,
    ModalTrigger,
    Pillbox,
    PillboxOption,
    Separator,
    Switch,
    Textarea,
} from '@/components/ui';
import MediaSelector from '@/components/admin/MediaSelector.vue';
import type { MediaValue } from '@/lib/media';
import { computed } from 'vue';

export interface LayoutForm {
    hideHeader: boolean;
    hideFooter: boolean;
    backgroundColor: string | null;
    backgroundImage: MediaValue | null;
    backgroundFixed: boolean;
    customCss: string;
    structuredData: string;
    sidebar: { menus: string[] };
}

const props = defineProps<{
    name: string;
    menus: { key: string; label: string }[];
    developer: boolean;
    errors: Partial<Record<string, string>>;
    description?: string;
    cssDescription?: string;
}>();

const layout = defineModel<LayoutForm>({ required: true });

const background = computed({
    get: () => (layout.value.backgroundImage ? [layout.value.backgroundImage] : []),
    set: (items: MediaValue[]) => {
        layout.value = { ...layout.value, backgroundImage: items[0] ?? null };
    },
});

const cssModal = `${props.name}-custom-css`;
const structuredDataModal = `${props.name}-structured-data`;
</script>

<template>
    <fieldset class="grid gap-2 pb-6">
        <Heading :level="2">Layout</Heading>
        <Description>{{ description ?? 'Optional design overrides for this page.' }}</Description>

        <div class="mt-4 flex flex-col gap-6">
            <div class="grid gap-4 md:grid-cols-2">
                <Switch v-model="layout.hideHeader" label="Hide site header" align="left" />
                <Switch v-model="layout.hideFooter" label="Hide site footer" align="left" />
            </div>

            <MediaSelector
                v-model="background"
                label="Background image"
                :types="['image']"
                :error="errors['layout.backgroundImage']"
            />

            <div class="grid gap-4 md:grid-cols-2">
                <ColorPicker
                    v-model="layout.backgroundColor"
                    clearable
                    label="Background color"
                    placeholder="Theme"
                    :error="errors['layout.backgroundColor']"
                />
                <div class="flex md:h-full md:items-center md:pt-5">
                    <Switch v-model="layout.backgroundFixed" label="Fixed background" align="left" />
                </div>
            </div>

            <Separator variant="subtle" />

            <Field>
                <Label>Menus to show</Label>
                <Pillbox
                    v-model="layout.sidebar.menus"
                    variant="combobox"
                    placeholder="Select menus…"
                    empty="No menus yet."
                >
                    <PillboxOption v-for="menu in menus" :key="menu.key" :value="menu.key">{{
                        menu.label
                    }}</PillboxOption>
                </Pillbox>
                <Description>
                    Create and edit menus in <Link href="/admin/settings/menus">Settings → Menus</Link>.
                </Description>
            </Field>

            <div class="flex flex-wrap gap-2">
                <ModalTrigger :name="cssModal">
                    <Button type="button" icon="code-bracket" variant="filled">{{
                        layout.customCss ? 'Edit custom CSS' : 'Add custom CSS'
                    }}</Button>
                </ModalTrigger>
                <ModalTrigger v-if="developer" :name="structuredDataModal">
                    <Button type="button" icon="code-bracket-square" variant="filled">{{
                        layout.structuredData ? 'Edit structured data' : 'Add structured data'
                    }}</Button>
                </ModalTrigger>
            </div>
            <FieldError :message="errors['layout.customCss'] ?? errors['layout.structuredData']" />
        </div>

        <Modal
            :name="cssModal"
            heading="Custom CSS"
            :description="cssDescription ?? 'Add custom CSS rules that apply only to this page.'"
            class="w-full md:max-w-2xl"
        >
            <div class="grid gap-6">
                <Textarea
                    v-model="layout.customCss"
                    :rows="12"
                    class="font-mono text-sm"
                    placeholder=".my-class { color: red; }"
                    :error="errors['layout.customCss']"
                />
                <div class="flex justify-end">
                    <ModalClose>
                        <Button type="button" variant="primary">Done</Button>
                    </ModalClose>
                </div>
            </div>
        </Modal>

        <Modal
            v-if="developer"
            :name="structuredDataModal"
            heading="Structured data"
            description="JSON-LD added to the structured data of this page only."
            class="w-full md:max-w-2xl"
        >
            <div class="grid gap-6">
                <Textarea
                    v-model="layout.structuredData"
                    :rows="14"
                    class="font-mono text-sm"
                    placeholder='{"@type": "SoftwareApplication", "name": "…"}'
                    :error="errors['layout.structuredData']"
                />
                <div class="flex justify-end">
                    <ModalClose>
                        <Button type="button" variant="primary">Done</Button>
                    </ModalClose>
                </div>
            </div>
        </Modal>
    </fieldset>
</template>
