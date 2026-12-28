<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';
import {
    Badge,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Callout,
    Input,
    Label,
    Modal,
    ModalClose,
    Pillbox,
    PillboxOption,
    Text,
} from '@/components/ui';

interface Role {
    id: number;
    key: string;
    name: string;
    bypass: boolean;
    is_protected: boolean;
    abilities: string[];
    members: number;
}

interface Resource {
    key: string;
    label: string;
    actions: { value: string; label: string }[];
}

interface RoleRow {
    uid: number;
    id: number | null;
    name: string;
    bypass: boolean;
    is_protected: boolean;
    members: number;
    grants: Record<string, string[]>;
    open: boolean;
}

const props = defineProps<{
    roles: Role[];
    resources: Resource[];
    can_create: boolean;
    can_edit: boolean;
    can_delete: boolean;
}>();

let nextUid = 0;

function grantsOf(abilities: string[]): Record<string, string[]> {
    return Object.fromEntries(
        props.resources.map((resource) => [
            resource.key,
            resource.actions.map((action) => action.value).filter((value) => abilities.includes(value)),
        ]),
    );
}

const form = useForm({
    roles: props.roles.map<RoleRow>((role) => ({
        uid: nextUid++,
        id: role.id,
        name: role.name,
        bypass: role.bypass,
        is_protected: role.is_protected,
        members: role.members,
        grants: grantsOf(role.abilities),
        open: false,
    })),
});

function addRole(): void {
    form.roles.push({
        uid: nextUid++,
        id: null,
        name: '',
        bypass: false,
        is_protected: false,
        members: 0,
        grants: grantsOf([]),
        open: true,
    });
}

const removing = ref<RoleRow | null>(null);

function confirmRemove(role: RoleRow): void {
    removing.value = role;
    modal('confirm-remove-role').show();
}

function remove(): void {
    form.roles = form.roles.filter((role) => role.uid !== removing.value?.uid);
    removing.value = null;
    modal('confirm-remove-role').close();
}

const errors = computed(() => form.errors as Record<string, string | undefined>);

function payload(rows: RoleRow[]) {
    return {
        roles: rows.map((role) => ({
            id: role.id,
            name: role.name,
            abilities: Object.values(role.grants).flat(),
        })),
    };
}

const saved = ref(JSON.stringify(payload(form.roles)));

warnWhenDirty(() => JSON.stringify(payload(form.roles)) !== saved.value);

function save(): void {
    form.transform((data) => payload(data.roles)).put('/admin/settings/roles', {
        preserveScroll: true,
        onSuccess: () => {
            const known = new Set(form.roles.map((role) => role.id));
            const created = props.roles.filter((role) => !known.has(role.id)).sort((a, b) => a.id - b.id);

            form.roles
                .filter((role) => role.id === null)
                .forEach((role, index) => {
                    role.id = created[index]?.id ?? null;
                });
            saved.value = JSON.stringify(payload(form.roles));
        },
    });
}
</script>

<template>
    <AdminLayout title="Roles">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Roles</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <div class="grid items-start gap-10 md:grid-cols-5">
            <div class="grid gap-4 md:col-span-3">
                <div>
                    <Label>Roles</Label>
                    <Text variant="subtle" class="mt-1">Control what each role can do across the admin.</Text>
                </div>

                <form class="grid gap-10" @submit.prevent="save">
                    <Callout v-if="errors.roles" variant="danger" icon="exclamation-triangle" :heading="errors.roles" />

                    <div class="grid gap-4">
                        <div
                            v-for="(role, index) in form.roles"
                            :key="role.uid"
                            class="overflow-hidden rounded-lg border border-zinc-200 dark:border-white/10"
                        >
                            <div class="flex items-center gap-2 bg-zinc-50 py-1.5 pr-1.5 pl-3 dark:bg-white/5">
                                <button
                                    type="button"
                                    class="relative flex min-w-0 flex-1 touch-target-y items-center gap-2 text-left"
                                    :aria-expanded="role.open"
                                    @click="role.open = !role.open"
                                >
                                    <span class="truncate text-sm font-medium text-zinc-800 dark:text-white">{{
                                        role.name !== '' ? role.name : 'Untitled role'
                                    }}</span>
                                    <Badge v-if="role.bypass" color="green" size="sm">Full access</Badge>
                                    <Badge v-else-if="role.is_protected" color="zinc" size="sm">System</Badge>
                                </button>

                                <Button
                                    size="sm"
                                    variant="subtle"
                                    square
                                    :icon="role.open ? 'chevron-up' : 'chevron-down'"
                                    :aria-expanded="role.open"
                                    icon-variant="micro"
                                    tooltip="Toggle"
                                    :aria-label="`Settings for ${role.name || 'Untitled role'}`"
                                    @click="role.open = !role.open"
                                />
                                <Button
                                    v-if="!role.is_protected && (role.id === null || can_delete)"
                                    size="sm"
                                    variant="subtle"
                                    square
                                    icon="x-mark"
                                    tooltip="Remove"
                                    :aria-label="`Remove ${role.name || 'Untitled role'}`"
                                    @click="confirmRemove(role)"
                                />
                            </div>

                            <div v-show="role.open" class="grid gap-6 p-4">
                                <Input
                                    v-model="role.name"
                                    label="Name"
                                    :readonly="role.is_protected"
                                    :error="errors[`roles.${index}.name`]"
                                    class="max-w-xs"
                                />

                                <Text v-if="role.bypass">This role has unrestricted access to everything.</Text>
                                <Text v-else-if="role.is_protected"
                                    >This role has no admin access and is assigned to new sign-ups.</Text
                                >
                                <div v-else class="grid gap-4">
                                    <Pillbox
                                        v-for="resource in resources"
                                        :key="resource.key"
                                        v-model="role.grants[resource.key]"
                                        :label="resource.label"
                                        placeholder="No access"
                                    >
                                        <PillboxOption
                                            v-for="action in resource.actions"
                                            :key="action.value"
                                            :value="action.value"
                                            >{{ action.label }}</PillboxOption
                                        >
                                    </Pillbox>
                                </div>
                            </div>
                        </div>

                        <div v-if="can_create">
                            <Button type="button" size="sm" icon="plus" @click="addRole">Add</Button>
                        </div>
                    </div>

                    <SaveBar v-if="can_edit" sticky :loading="form.processing" />
                </form>
            </div>
        </div>

        <Modal name="confirm-remove-role" heading="Delete role" class="md:w-96">
            <template v-if="removing && removing.members > 0">
                <Text
                    >{{ removing.members === 1 ? '1 person has' : `${removing.members} people have` }} this role. Give
                    {{ removing.members === 1 ? 'them' : 'each of them' }} another role before you delete it.</Text
                >
                <div class="mt-6 flex justify-end">
                    <ModalClose>
                        <Button>Close</Button>
                    </ModalClose>
                </div>
            </template>
            <template v-else>
                <Text>This role will be removed when you save.</Text>
                <div class="mt-6 flex justify-end gap-3">
                    <ModalClose>
                        <Button variant="ghost">Cancel</Button>
                    </ModalClose>
                    <Button variant="danger" icon="trash" @click="remove">Remove</Button>
                </div>
            </template>
        </Modal>
    </AdminLayout>
</template>
