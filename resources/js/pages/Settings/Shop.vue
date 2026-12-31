<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import SaveBar from '@/components/admin/SaveBar.vue';
import SettingsTabs from '@/components/admin/SettingsTabs.vue';
import { clearErrorsOnChange } from '@/lib/saving';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { warnWhenDirty } from '@/lib/dirty';
import {
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    FieldError,
    Heading,
    Input,
    Label,
    Pillbox,
    PillboxOption,
    Separator,
    Switch,
} from '@/components/ui';

interface Rate {
    name: string;
    amount: string;
}

interface ShopForm {
    countries: string[];
    rates: Rate[];
    automatic_tax: boolean;
    prices_include_tax: boolean;
}

const props = defineProps<{
    form: ShopForm;
    country_options: { value: string; label: string }[];
    max_rates: number;
    currency_symbol: string;
    can_edit: boolean;
}>();

const form = useForm<ShopForm>(JSON.parse(JSON.stringify(props.form)));
clearErrorsOnChange(form, () => form.data());

warnWhenDirty(() => form.isDirty && !form.processing);

function error(key: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[key];
}

function addRate(): void {
    if (form.rates.length < props.max_rates) {
        form.rates.push({ name: '', amount: '' });
    }
}

function removeRate(index: number): void {
    form.rates.splice(index, 1);
}

function update(): void {
    form.put('/admin/settings/shop', {
        preserveScroll: true,
        onSuccess: () => form.defaults(),
    });
}
</script>

<template>
    <AdminLayout title="Shop">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem href="/admin/settings/general">Settings</BreadcrumbsItem>
                <BreadcrumbsItem>Shop</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <SettingsTabs />

        <form class="max-w-2xl space-y-10" data-shop-settings novalidate @submit.prevent="update">
            <div class="space-y-6">
                <Heading size="lg" :level="2">Shipping</Heading>

                <Pillbox
                    v-model="form.countries"
                    label="Ship to"
                    description="Items that need shipping can only be bought from these countries."
                    placeholder="Choose countries…"
                    :error="form.errors.countries"
                >
                    <PillboxOption
                        v-for="option in country_options"
                        :key="option.value"
                        :value="option.value"
                        :label="option.label"
                    />
                </Pillbox>

                <div class="space-y-3">
                    <Label class="flex">Shipping rates</Label>

                    <div v-for="(rate, index) in form.rates" :key="index" class="space-y-3" data-field>
                        <div class="grid grid-cols-[1fr_9rem_auto] items-start gap-3" data-shipping-rate>
                            <Input
                                v-model="rate.name"
                                placeholder="e.g. Standard delivery"
                                aria-label="Rate name"
                                :aria-invalid="error(`rates.${index}.name`) ? 'true' : undefined"
                                :aria-describedby="error(`rates.${index}.name`) ? `rate-${index}-name` : undefined"
                            />
                            <Input
                                v-model="rate.amount"
                                type="number"
                                min="0"
                                step="0.01"
                                placeholder="Price"
                                aria-label="Rate price"
                                :aria-invalid="error(`rates.${index}.amount`) ? 'true' : undefined"
                                :aria-describedby="error(`rates.${index}.amount`) ? `rate-${index}-amount` : undefined"
                                :prefix="currency_symbol"
                            />
                            <Button
                                variant="subtle"
                                icon="x-mark"
                                :aria-label="rate.name ? `Remove ${rate.name}` : 'Remove rate'"
                                @click="removeRate(index)"
                            />
                        </div>
                        <FieldError :id="`rate-${index}-name`" :message="error(`rates.${index}.name`)" />
                        <FieldError :id="`rate-${index}-amount`" :message="error(`rates.${index}.amount`)" />
                    </div>
                    <FieldError :message="error('rates')" />

                    <Button v-if="form.rates.length < max_rates" size="sm" icon="plus" @click="addRate"
                        >Add rate</Button
                    >
                </div>
            </div>

            <Separator variant="subtle" />

            <div class="space-y-6">
                <Heading size="lg" :level="2">Tax</Heading>

                <Switch
                    v-model="form.automatic_tax"
                    align="left"
                    label="Calculate tax with Stripe Tax"
                    description="Turn Stripe Tax on in your Stripe dashboard first, or checkout will fail."
                />

                <Switch
                    v-model="form.prices_include_tax"
                    align="left"
                    label="Prices include tax"
                    :disabled="!form.automatic_tax"
                />
            </div>

            <SaveBar v-if="can_edit" sticky :loading="form.processing" />
        </form>
    </AdminLayout>
</template>
