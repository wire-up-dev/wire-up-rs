<script setup lang="ts">
import { VueDraggable } from 'vue-draggable-plus';
import { computed, ref, watch } from 'vue';
import { Button, Card, Description, FieldError, Heading, Icon, Label, Text } from '@/components/ui';
import { fetchRecords, selectRecords, type RecordSummary } from '@/lib/records';

const props = withDefaults(
    defineProps<{
        recordTypeId: number | null;
        max?: number;
        reorderable?: boolean;
        label?: string;
        help?: string;
        error?: string;
        exclude?: number | null;
    }>(),
    { max: 30, reorderable: true, exclude: null },
);

const ids = defineModel<string[]>({ required: true });

const known = ref<Record<string, RecordSummary>>({});
const name = ref('');

const selected = computed({
    get: () => ids.value.map((id) => known.value[id]).filter((record): record is RecordSummary => record !== undefined),
    set: (records: RecordSummary[]) => {
        ids.value = records.map((record) => record.id);
    },
});

const buttonLabel = computed(() => (selected.value.length === 0 ? `Select ${name.value || 'records'}` : 'Add more'));

async function resolve(): Promise<void> {
    if (props.recordTypeId === null) {
        return;
    }

    const missing = ids.value.filter((id) => known.value[id] === undefined);

    if (missing.length === 0 && name.value !== '') {
        return;
    }

    const page = await fetchRecords(props.recordTypeId, missing);

    name.value = page.name;
    known.value = { ...known.value, ...Object.fromEntries(page.items.map((record) => [record.id, record])) };
}

watch(
    () => [props.recordTypeId, ids.value.join(',')],
    ([typeId], previous) => {
        if (previous && typeId !== previous[0]) {
            known.value = {};
            name.value = '';
        }
        void resolve();
    },
    { immediate: true },
);

async function open(): Promise<void> {
    if (props.recordTypeId === null) {
        return;
    }

    const chosen = await selectRecords({
        recordTypeId: props.recordTypeId,
        max: props.max,
        selected: selected.value.map((record) => record.id),
        exclude: props.exclude,
    });

    if (chosen !== null) {
        ids.value = [...new Set(chosen)].slice(0, props.max);
    }
}

function remove(id: string): void {
    ids.value = ids.value.filter((chosen) => chosen !== id);
}
</script>

<template>
    <div>
        <Label v-if="label" class="mb-2 block">{{ label }}</Label>

        <Card size="sm">
            <Text v-if="recordTypeId === null" variant="subtle">Choose a content type first.</Text>

            <template v-else>
                <VueDraggable
                    v-if="selected.length > 0"
                    v-model="selected"
                    handle="[data-record-handle]"
                    :animation="150"
                    :disabled="!reorderable"
                    class="mb-4 flex flex-col gap-2"
                >
                    <div
                        v-for="record in selected"
                        :key="record.id"
                        class="flex items-center gap-3 rounded-lg border border-zinc-200 bg-zinc-50/80 px-2 py-1.5 dark:border-white/10 dark:bg-white/5"
                    >
                        <button
                            v-if="reorderable"
                            type="button"
                            data-record-handle
                            aria-label="Drag to reorder"
                            class="relative shrink-0 touch-target cursor-grab text-zinc-400 hover:text-zinc-600 dark:hover:text-zinc-200"
                        >
                            <Icon name="bars-3" class="size-5" />
                        </button>

                        <span
                            class="size-9 shrink-0 overflow-hidden rounded-md border border-zinc-200 bg-zinc-100 dark:border-white/10 dark:bg-white/10"
                        >
                            <img
                                v-if="record.thumbnail"
                                :src="record.thumbnail"
                                alt=""
                                class="size-full object-cover"
                                loading="lazy"
                            />
                            <span
                                v-else
                                class="flex size-full items-center justify-center text-zinc-300 dark:text-zinc-600"
                            >
                                <Icon name="photo" class="size-4" />
                            </span>
                        </span>

                        <Heading class="min-w-0 flex-1 truncate">{{ record.title }}</Heading>

                        <Button
                            size="sm"
                            variant="subtle"
                            square
                            icon="x-mark"
                            tooltip="Remove"
                            :aria-label="`Remove ${record.title}`"
                            @click="remove(record.id)"
                        />
                    </div>
                </VueDraggable>

                <div class="flex items-center justify-between gap-4">
                    <Button
                        v-if="selected.length > 0 && max === 1"
                        variant="filled"
                        size="sm"
                        icon="arrows-right-left"
                        @click="open"
                        >Change</Button
                    >
                    <Button v-else-if="ids.length < max" variant="filled" size="sm" icon="plus" @click="open">{{
                        buttonLabel
                    }}</Button>
                    <Text v-else variant="subtle" size="sm">Maximum of {{ max }} reached.</Text>

                    <Text v-if="selected.length > 1 && reorderable" variant="subtle" size="sm">Drag to reorder</Text>
                </div>
            </template>
        </Card>

        <Description v-if="help" class="mt-1">{{ help }}</Description>
        <FieldError :message="error" />
    </div>
</template>
