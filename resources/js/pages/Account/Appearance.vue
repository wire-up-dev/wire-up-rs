<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref, watch } from 'vue';
import { Radio, RadioGroup, Switch } from '@/components/ui';
import AccountLayout from '@/layouts/AccountLayout.vue';
import { useAdmin } from '@/lib/admin';
import { type Appearance, applyAppearance } from '@/lib/appearance';

const props = defineProps<{ appearance: Appearance }>();

const appearance = ref<Appearance>(props.appearance);

watch(appearance, (value) => {
    applyAppearance(value);
    router.put('/admin/account/appearance', { appearance: value }, { preserveScroll: true, preserveState: true });
});

const { admin } = useAdmin();
const singleKeys = ref(admin.value?.user.single_key_shortcuts ?? true);

watch(singleKeys, (value) => {
    router.put(
        '/admin/account/shortcuts',
        { single_key_shortcuts: value },
        { preserveScroll: true, preserveState: true },
    );
});
</script>

<template>
    <AccountLayout title="Appearance">
        <RadioGroup v-model="appearance" label="Theme" variant="segmented">
            <Radio value="light" label="Light" icon="sun" />
            <Radio value="dark" label="Dark" icon="moon" />
            <Radio value="system" label="System" icon="computer-desktop" />
        </RadioGroup>
        <Switch
            v-model="singleKeys"
            label="Single-key shortcuts"
            description="Turn off if keys such as N, G or / act when you don’t mean them to."
            class="mt-8"
        />
    </AccountLayout>
</template>
