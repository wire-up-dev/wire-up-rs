<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { clearErrorsOnChange } from '@/lib/saving';
import { computed, onBeforeUnmount, ref } from 'vue';
import {
    Button,
    Heading,
    Icon,
    Input,
    Label,
    Link,
    Modal,
    ModalClose,
    Spacer,
    Subheading,
    Text,
} from '@/components/ui';
import AccountLayout from '@/layouts/AccountLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import { modal } from '@/lib/modals';

const props = defineProps<{
    user: { name: string; email: string; verified: boolean; photo_url: string | null };
}>();

const form = useForm('post', '/admin/account', {
    name: props.user.name,
    email: props.user.email,
    photo: null as File | null,
    remove_photo: false,
});
clearErrorsOnChange(form, () => form.data());

const deletion = useForm({ password: '' });

const fileInput = ref<HTMLInputElement | null>(null);
const preview = ref<string | null>(null);

warnWhenDirty(() => form.isDirty && !form.processing);

const shownPhoto = computed(() => preview.value ?? (form.remove_photo ? null : props.user.photo_url));

function clearPreview(): void {
    if (preview.value) {
        URL.revokeObjectURL(preview.value);
    }

    preview.value = null;
}

onBeforeUnmount(clearPreview);

function choosePhoto(event: Event): void {
    const file = (event.target as HTMLInputElement).files?.[0] ?? null;

    clearPreview();
    form.photo = file;
    form.remove_photo = false;
    preview.value = file ? URL.createObjectURL(file) : null;
}

function removePhoto(): void {
    clearPreview();
    form.photo = null;
    form.remove_photo = true;

    if (fileInput.value) {
        fileInput.value.value = '';
    }
}

function update(): void {
    form.submit({
        forceFormData: true,
        preserveScroll: true,
        onSuccess: () => {
            clearPreview();
            form.photo = null;
            form.remove_photo = false;
            form.defaults();
        },
    });
}

function resendVerification(): void {
    router.post('/account/verification', {}, { preserveScroll: true });
}

function destroy(): void {
    deletion.post('/account/delete', { preserveScroll: true, onFinish: () => deletion.reset() });
}
</script>

<template>
    <AccountLayout title="Profile">
        <form class="space-y-8" novalidate @submit.prevent="update">
            <div class="flex flex-row items-start justify-between gap-8">
                <div class="grid grow gap-2">
                    <Label>Profile photo</Label>
                    <Text>Recommended 300 x 300</Text>
                    <input
                        ref="fileInput"
                        type="file"
                        accept="image/png, image/jpeg"
                        class="hidden"
                        @change="choosePhoto"
                    />
                    <div class="mt-1 flex gap-3">
                        <Button size="sm" variant="filled" type="button" @click="fileInput?.click()">
                            {{ shownPhoto ? 'Change' : 'Upload' }}
                        </Button>
                        <Button v-if="shownPhoto" size="sm" variant="filled" type="button" @click="removePhoto">
                            Remove
                        </Button>
                    </div>
                    <Text v-if="form.errors.photo" class="text-red-700 dark:text-red-300">{{ form.errors.photo }}</Text>
                </div>
                <div
                    class="relative flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-zinc-200 bg-zinc-100 dark:border-white/10 dark:bg-white/10"
                >
                    <img v-if="shownPhoto" :src="shownPhoto" :alt="user.name" class="size-full object-cover" />
                    <Icon v-else name="user" variant="solid" class="text-zinc-500 dark:text-zinc-300" />
                </div>
            </div>

            <Input v-model="form.name" label="Full name" required autocomplete="name" :error="form.errors.name" />

            <div>
                <Input
                    v-model="form.email"
                    type="email"
                    label="Email"
                    required
                    autocomplete="email"
                    :error="form.errors.email"
                    @blur="form.validate('email')"
                />

                <Text v-if="!user.verified" class="mt-4">
                    Your email address is unverified.
                    <Link
                        class="relative inline-block cursor-pointer touch-target-y text-sm"
                        @click="resendVerification"
                    >
                        Click here to re-send the verification email.
                    </Link>
                </Text>
            </div>

            <Button variant="primary" type="submit" icon="check" :loading="form.processing" data-save>Save</Button>
        </form>

        <section class="mt-12 space-y-6 md:mt-20">
            <div>
                <Heading :level="2">Delete account</Heading>
                <Subheading>Delete your account and all of its resources</Subheading>
            </div>

            <Button class="text-red-600 dark:text-red-300" @click="modal('confirm-user-deletion').show()"
                >Delete account</Button
            >
        </section>

        <Modal name="confirm-user-deletion" label="Delete account" class="max-w-lg">
            <form class="space-y-6" novalidate @submit.prevent="destroy">
                <div>
                    <Heading size="lg">Are you sure you want to delete your account?</Heading>
                    <Subheading>
                        Once your account is deleted, all of its resources and data will be permanently deleted. Please
                        enter your password to confirm you would like to permanently delete your account.
                    </Subheading>
                </div>

                <Input
                    v-model="deletion.password"
                    type="password"
                    label="Password"
                    autocomplete="current-password"
                    viewable
                    :error="deletion.errors.password"
                />

                <div class="flex gap-2">
                    <Spacer />
                    <ModalClose>
                        <Button variant="filled" type="button">Cancel</Button>
                    </ModalClose>
                    <Button variant="danger" type="submit" :loading="deletion.processing">Delete account</Button>
                </div>
            </form>
        </Modal>
    </AccountLayout>
</template>
