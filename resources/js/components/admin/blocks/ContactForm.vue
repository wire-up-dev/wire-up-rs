<script setup lang="ts">
import { computed, reactive } from 'vue';
import { VueDraggable } from 'vue-draggable-plus';
import {
    Button,
    Card,
    ColorPicker,
    Dropdown,
    Heading,
    Icon,
    Input,
    Label,
    Menu,
    MenuItem,
    MenuSeparator,
    Radio,
    RadioGroup,
    Select,
    SelectOption,
    Switch,
    Textarea,
} from '@/components/ui';
import BlockRichText from './BlockRichText.vue';
import BlockText from './BlockText.vue';
import { openItems, plainTitle, translatedText, type BlockFormProps, type Translated } from './fields';
import ReorderHandle from '@/components/admin/ReorderHandle.vue';
import HeadingOptions from './HeadingOptions.vue';

type BuiltinField = { required: boolean; label: Translated; placeholder: Translated; column: string };

type CustomField = {
    id: string;
    label: Translated;
    type: string;
    required: boolean;
    options: string | null;
    column: string;
};

const props = defineProps<
    BlockFormProps & {
        content: {
            formName: string | null;
            heading: Translated;
            description: Translated;
            layout: string;
            fieldOrder: string[];
            fields: Record<string, BuiltinField>;
            customFields: CustomField[];
            submitText: Translated;
            successMessage: Translated;
            recipient: string | null;
            autoReply: boolean;
            autoReplySubject: Translated;
            autoReplyMessage: Translated;
            hasBackground: boolean;
            panelBg: string | null;
            panelText: string | null;
            textareaRows: number | string | null;
            submitAlign: string;
        };
    }
>();

defineEmits<{ switchLocale: [] }>();

const builtins: Record<string, string> = {
    name: 'Name',
    email: 'Email',
    phone: 'Phone',
    subject: 'Subject',
    message: 'Message',
};

const fieldTypes: Record<string, string> = {
    text: 'Text',
    textarea: 'Paragraph',
    email: 'Email',
    tel: 'Phone',
    number: 'Number',
    select: 'Dropdown',
    checkbox: 'Checkbox',
};

const openBuiltins = reactive(new Set<string>());

const customFields = computed(() => (Array.isArray(props.content.customFields) ? props.content.customFields : []));

const custom = (token: string) => customFields.value.find((field) => field.id === token);

const order = computed({
    get: () =>
        (Array.isArray(props.content.fieldOrder) ? props.content.fieldOrder : Object.keys(builtins)).filter(
            (token) => token in builtins || custom(token) !== undefined,
        ),
    set: (tokens) => {
        props.content.fieldOrder = [...tokens];
    },
});

const missingBuiltins = computed(() => Object.keys(builtins).filter((key) => !order.value.includes(key)));

function isOpen(token: string): boolean {
    return token in builtins ? openBuiltins.has(token) : openItems.has(token);
}

function toggle(token: string): void {
    const set = token in builtins ? openBuiltins : openItems;

    if (set.has(token)) {
        set.delete(token);
    } else {
        set.add(token);
    }
}

function fieldsObject(): Record<string, BuiltinField> {
    if (
        props.content.fields === null ||
        typeof props.content.fields !== 'object' ||
        Array.isArray(props.content.fields)
    ) {
        props.content.fields = {};
    }

    return props.content.fields;
}

function addBuiltin(key: string): void {
    const fields = fieldsObject();
    fields[key] ??= { required: false, label: [], placeholder: [], column: 'left' };
    order.value = [...order.value, key];
}

function addCustom(): void {
    const id = crypto.randomUUID();

    props.content.customFields = [
        ...customFields.value,
        { id, label: [], type: 'text', required: false, options: '', column: 'left' },
    ];
    order.value = [...order.value, id];
    openItems.add(id);
}

function remove(token: string): void {
    order.value = order.value.filter((entry) => entry !== token);
    props.content.customFields = customFields.value.filter((field) => field.id !== token);
}

function title(token: string): string {
    if (token in builtins) {
        return builtins[token];
    }

    const name = plainTitle(translatedText(custom(token)?.label, props.locale));

    return name !== '' ? name : 'Custom field';
}
</script>

<template>
    <div class="flex flex-col gap-6">
        <Input
            v-model="content.formName"
            label="Form name"
            placeholder="e.g. Massage enquiry"
            description="Shown in the notification email so you know which form was submitted."
        />

        <BlockRichText
            :target="content"
            field="heading"
            label="Heading"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="description"
            label="Subheading"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <RadioGroup v-model="content.layout" variant="segmented" label="Layout">
            <Radio value="stacked" label="Stacked" />
            <Radio value="split" label="Split" />
            <Radio value="full" label="Full width" />
        </RadioGroup>

        <div class="flex flex-col gap-2">
            <Label>Fields</Label>

            <VueDraggable
                v-model="order"
                handle="[data-field-handle]"
                data-reorder-list
                :animation="150"
                class="flex flex-col gap-3"
            >
                <Card v-for="(token, index) in order" :key="token" size="sm" class="overflow-hidden p-0!">
                    <div class="flex items-center justify-between gap-3 bg-zinc-100 px-3 py-2 dark:bg-white/10">
                        <ReorderHandle data-field-handle v-model="order" :index="index" :name="title(token)"
                            ><Icon name="bars-3" variant="mini"
                        /></ReorderHandle>

                        <button
                            type="button"
                            class="group relative flex min-w-0 grow touch-target-y items-center gap-2 rounded-md text-left"
                            :aria-expanded="isOpen(token)"
                            :data-item-toggle="token"
                            @click="toggle(token)"
                        >
                            <Heading class="truncate">{{ title(token) }}</Heading>
                            <Icon
                                :name="isOpen(token) ? 'chevron-up' : 'chevron-down'"
                                variant="mini"
                                class="ml-auto shrink-0 text-zinc-400 group-hover:text-zinc-800 dark:group-hover:text-white"
                            />
                        </button>

                        <div class="flex shrink-0 items-center gap-1">
                            <Button
                                type="button"
                                size="sm"
                                variant="subtle"
                                icon="trash"
                                :aria-label="`Remove ${title(token)}`"
                                @click="remove(token)"
                            />
                        </div>
                    </div>

                    <div v-if="isOpen(token)" class="flex flex-col gap-4 p-4">
                        <template v-if="token in builtins && content.fields[token]">
                            <Switch v-model="content.fields[token].required" label="Required" align="left" />
                            <div class="grid gap-4 md:grid-cols-2">
                                <BlockText
                                    :target="content.fields[token]"
                                    field="label"
                                    label="Label"
                                    :note="builtins[token]"
                                    :locale="locale"
                                    :multi-locale="multiLocale"
                                    @switch-locale="$emit('switchLocale')"
                                />
                                <BlockText
                                    :target="content.fields[token]"
                                    field="placeholder"
                                    label="Placeholder"
                                    :locale="locale"
                                    :multi-locale="multiLocale"
                                    @switch-locale="$emit('switchLocale')"
                                />
                            </div>
                            <RadioGroup
                                v-if="content.layout === 'split'"
                                v-model="content.fields[token].column"
                                variant="segmented"
                                size="sm"
                                label="Column"
                            >
                                <Radio value="left" label="Left" />
                                <Radio value="right" label="Right" />
                            </RadioGroup>
                        </template>
                        <template v-else-if="custom(token)">
                            <BlockText
                                :target="custom(token)!"
                                field="label"
                                label="Label"
                                :locale="locale"
                                :multi-locale="multiLocale"
                                @switch-locale="$emit('switchLocale')"
                            />
                            <Select v-model="custom(token)!.type" variant="listbox" label="Type">
                                <SelectOption
                                    v-for="(name, value) in fieldTypes"
                                    :key="value"
                                    :value="value"
                                    :label="name"
                                />
                            </Select>
                            <Textarea
                                v-if="custom(token)!.type === 'select'"
                                v-model="custom(token)!.options"
                                label="Options"
                                :rows="4"
                                placeholder="One option per line"
                            />
                            <Switch v-model="custom(token)!.required" label="Required" align="left" />
                            <RadioGroup
                                v-if="content.layout === 'split'"
                                v-model="custom(token)!.column"
                                variant="segmented"
                                size="sm"
                                label="Column"
                            >
                                <Radio value="left" label="Left" />
                                <Radio value="right" label="Right" />
                            </RadioGroup>
                        </template>
                    </div>
                </Card>
            </VueDraggable>

            <div>
                <Dropdown align="start">
                    <template #trigger>
                        <Button type="button" size="sm" icon="plus" icon-trailing="chevron-down">Add field</Button>
                    </template>
                    <Menu>
                        <MenuItem v-for="key in missingBuiltins" :key="key" @select="addBuiltin(key)">{{
                            builtins[key]
                        }}</MenuItem>
                        <MenuSeparator v-if="missingBuiltins.length > 0" />
                        <MenuItem @select="addCustom">Custom field</MenuItem>
                    </Menu>
                </Dropdown>
            </div>
        </div>

        <BlockText
            :target="content"
            field="submitText"
            label="Submit button text"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />
        <BlockRichText
            :target="content"
            field="successMessage"
            label="Success message"
            :locale="locale"
            :multi-locale="multiLocale"
            @switch-locale="$emit('switchLocale')"
        />

        <Input
            v-model="content.recipient"
            label="Send submissions to"
            placeholder="Defaults to your site contact email"
            description="Separate multiple addresses with a comma."
        />

        <Switch
            v-model="content.autoReply"
            label="Send an automatic reply"
            description="Sent only when the visitor gives an email address."
            align="left"
        />

        <template v-if="content.autoReply === true">
            <BlockText
                :target="content"
                field="autoReplySubject"
                label="Reply subject"
                placeholder="Thanks for your message"
                :locale="locale"
                :multi-locale="multiLocale"
                @switch-locale="$emit('switchLocale')"
            />
            <BlockRichText
                :target="content"
                field="autoReplyMessage"
                label="Reply message"
                placeholder="We got your message and will reply soon."
                toolbar="bold italic | bullet ordered | link ~ undo redo"
                :locale="locale"
                :multi-locale="multiLocale"
                @switch-locale="$emit('switchLocale')"
            />
        </template>

        <Switch v-model="content.hasBackground" label="Use background color" align="left" />

        <div class="grid gap-4 md:grid-cols-2">
            <ColorPicker v-model="content.panelBg" clearable label="Form panel background" placeholder="None" />
            <ColorPicker v-model="content.panelText" clearable label="Form panel text" placeholder="Theme" />
        </div>

        <div class="grid gap-4 md:grid-cols-2">
            <Input v-model="content.textareaRows" type="number" min="2" max="30" label="Message box rows" />
            <RadioGroup v-model="content.submitAlign" variant="segmented" label="Submit button">
                <Radio value="left" icon="bars-3-bottom-left" label="Left" />
                <Radio value="center" icon="bars-3" label="Center" />
                <Radio value="right" icon="bars-3-bottom-right" label="Right" />
            </RadioGroup>
        </div>

        <HeadingOptions :target="content" />
    </div>
</template>
