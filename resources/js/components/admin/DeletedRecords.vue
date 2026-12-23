<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import EmptyState from '@/components/admin/EmptyState.vue';
import {
    Button,
    Modal,
    ModalClose,
    Spacer,
    Table,
    TableCell,
    TableColumn,
    TableColumns,
    TableRow,
    TableRows,
    Text,
} from '@/components/ui';
import type { Paginator } from '@/components/ui/pagination';
import { modal } from '@/lib/modals';

export interface DeletedRow {
    id: number;
    title: string;
    deleted_at: string;
    deleted_by: string;
    days_left: number;
}

const props = defineProps<{ items: Paginator<DeletedRow>; base: string }>();

const removing = ref<DeletedRow | null>(null);

function titleOf(row: DeletedRow): string {
    return row.title !== '' ? row.title : 'Untitled';
}

function restore(row: DeletedRow): void {
    router.post(`${props.base}/${row.id}/restore`, {}, { preserveScroll: true });
}

function confirmPurge(row: DeletedRow): void {
    removing.value = row;
    modal('confirm-purge').show();
}

function purge(): void {
    if (!removing.value) {
        return;
    }

    router.delete(`${props.base}/${removing.value.id}/deleted`, {
        preserveScroll: true,
        onFinish: () => modal('confirm-purge').close(),
    });
}
</script>

<template>
    <div class="grid grid-cols-1 gap-6">
        <Table v-if="items.data.length > 0" :paginate="items" scroll>
            <TableColumns>
                <TableColumn>Title</TableColumn>
                <TableColumn class="max-md:hidden">Deleted</TableColumn>
                <TableColumn class="max-md:hidden">Deleted by</TableColumn>
                <TableColumn class="whitespace-nowrap">Days left</TableColumn>
                <TableColumn />
            </TableColumns>
            <TableRows>
                <TableRow v-for="row in items.data" :key="row.id">
                    <TableCell>
                        <Text variant="strong">{{ titleOf(row) }}</Text>
                    </TableCell>
                    <TableCell class="whitespace-nowrap max-md:hidden">{{ row.deleted_at }}</TableCell>
                    <TableCell class="whitespace-nowrap max-md:hidden">{{ row.deleted_by }}</TableCell>
                    <TableCell>{{ row.days_left }}</TableCell>
                    <TableCell align="end">
                        <div class="flex justify-end gap-2">
                            <Button size="sm" icon="arrow-uturn-left" @click="restore(row)">Restore</Button>
                            <Button
                                size="sm"
                                variant="ghost"
                                icon="trash"
                                icon-variant="outline"
                                square
                                tooltip="Delete for good"
                                @click="confirmPurge(row)"
                            />
                        </div>
                    </TableCell>
                </TableRow>
            </TableRows>
        </Table>
        <EmptyState v-else icon="trash" heading="Nothing deleted" text="Deleted items stay here for 30 days." />

        <Modal name="confirm-purge" heading="Delete for good?" class="min-w-88">
            <Text>
                "<span class="text-black dark:text-white">{{ removing ? titleOf(removing) : '' }}</span>" can’t be
                restored after this.
            </Text>
            <div class="mt-6 flex gap-3">
                <Spacer />
                <ModalClose>
                    <Button>Cancel</Button>
                </ModalClose>
                <Button variant="danger" @click="purge">Delete for good</Button>
            </div>
        </Modal>
    </div>
</template>
