<script setup lang="ts">
import { computed, nextTick, onMounted, reactive, ref, watch } from 'vue';

import { sendJson, ValidationFailed } from '@/lib/http';

import BookingCalendar from './BookingCalendar.vue';
import { shiftMonth, useMonth } from './month';
import { renderTurnstile } from './turnstile';
import { browserTimezone, errorClass, primaryClass, type BookProps } from './types';

type Step = 'service' | 'time' | 'details' | 'confirm' | 'done';
type Field = 'name' | 'email' | 'phone' | 'notes';

const props = defineProps<BookProps>();
const labels = props.labels;

const step = ref<Step>('service');
const serviceId = ref<number | null>(null);
const slot = ref('');
const timezone = ref(props.site_timezone);
const details = reactive({ name: props.name, email: props.email, phone: '', notes: '', website: '' });
const errors = reactive<Partial<Record<Field | 'time' | 'form', string>>>({});
const busy = ref(false);
const booked = reactive({ when: '', manage_url: '' });
const turnstileToken = ref('');
const turnstileBox = ref<HTMLElement | null>(null);

const { view, loading, failed, load } = useMonth(props.slots_url, () => ({ service: String(serviceId.value ?? '') }));

const service = computed(() => props.services.find((option) => option.id === serviceId.value) ?? null);
const submitLabel = computed(() =>
    service.value?.charges ? `${props.pay} · ${service.value.charge_price}` : props.submit,
);

const chosenLabel = computed(() => {
    for (const day of view.value?.days ?? []) {
        const time = day.times.find((option) => option.value === slot.value);
        if (time) {
            return `${day.label}, ${time.label}`;
        }
    }

    return '';
});

const order: Step[] = ['service', 'time', 'details', 'confirm'];

function clearErrors(): void {
    for (const key of Object.keys(errors) as (keyof typeof errors)[]) {
        delete errors[key];
    }
}

function chooseService(id: number): void {
    serviceId.value = id;
    slot.value = '';
    step.value = 'time';
    clearErrors();
    void load(null, timezone.value);
}

function goTo(target: Step): void {
    if (order.indexOf(target) >= order.indexOf(step.value) || (target === 'service' && props.services.length < 2)) {
        return;
    }
    step.value = target;
}

function pick(value: string): void {
    slot.value = value;
    delete errors.time;
    if (step.value === 'time') {
        step.value = 'details';
    }
}

function changeMonth(stepBy: number): void {
    slot.value = '';
    void load(shiftMonth(view.value?.month ?? '', stepBy), timezone.value);
}

function changeTimezone(zone: string): void {
    timezone.value = zone;
    slot.value = '';
    void load(view.value?.month ?? null, zone);
}

function message(key: string, attribute: string, max?: number): string {
    return (labels[key] ?? '').replace(':attribute', labels[attribute] ?? attribute).replace(':max', String(max ?? ''));
}

function validateDetails(): boolean {
    clearErrors();
    const name = details.name.trim();
    const email = details.email.trim();
    const phone = details.phone.trim();

    if (name === '') {
        errors.name = message('required', 'name_attribute');
    } else if (name.length > 120) {
        errors.name = message('too_long', 'name_attribute', 120);
    }
    if (email === '') {
        errors.email = message('required', 'email_attribute');
    } else if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
        errors.email = message('invalid_email', 'email_attribute');
    }
    if (props.phone === 'required' && phone === '') {
        errors.phone = message('required', 'phone_attribute');
    } else if (phone.length > 40) {
        errors.phone = message('too_long', 'phone_attribute', 40);
    }
    if (details.notes.length > 2000) {
        errors.notes = message('too_long', 'notes', 2000);
    }

    return Object.keys(errors).length === 0;
}

function toConfirm(): void {
    if (!validateDetails()) {
        return;
    }
    if (!chosenLabel.value) {
        step.value = 'time';
        errors.time = labels.pick_first;
        return;
    }
    step.value = 'confirm';
}

async function book(): Promise<void> {
    if (busy.value) {
        return;
    }
    busy.value = true;
    clearErrors();

    try {
        const result = await sendJson<{ when?: string; manage_url?: string; redirect?: string }>(
            'POST',
            props.book_url,
            {
                service: serviceId.value,
                start: slot.value,
                name: details.name,
                email: details.email,
                phone: props.phone === 'off' ? '' : details.phone,
                notes: details.notes,
                timezone: timezone.value,
                website: details.website,
                started: props.started,
                turnstile: turnstileToken.value,
            },
        );
        if (result.redirect) {
            window.location.href = result.redirect;
            return;
        }
        booked.when = result.when ?? '';
        booked.manage_url = result.manage_url ?? '';
        step.value = 'done';
    } catch (error) {
        if (!(error instanceof ValidationFailed)) {
            errors.form = labels.failed;
            return;
        }
        Object.assign(errors, error.errors);
        if (error.errors.time) {
            slot.value = '';
            step.value = 'time';
            void load(view.value?.month ?? null, timezone.value);
        } else if (['name', 'email', 'phone', 'notes'].some((field) => field in error.errors)) {
            step.value = 'details';
        }
    } finally {
        busy.value = false;
    }
}

watch(step, async (current) => {
    if (current === 'confirm' && props.turnstile) {
        turnstileToken.value = '';
        await nextTick();
        if (turnstileBox.value) {
            renderTurnstile(turnstileBox.value, props.turnstile, (token) => (turnstileToken.value = token));
        }
    }
});

onMounted(() => {
    timezone.value = browserTimezone(props.site_timezone);
    const only = props.services.length === 1 ? props.services[0] : undefined;
    if (only) {
        chooseService(only.id);
    }
});

const recapClass = 'mb-6 flex flex-wrap items-baseline justify-between gap-2 border-b border-current/10 pb-4 text-sm';
const linkClass = 'cursor-pointer text-(--wire-accent) underline';
const panelClass = 'wire-card rounded-(--wire-radius) bg-(--wire-card-bg) p-6 text-(--wire-card-text)';
const inputClass =
    'wire-field w-full min-w-0 rounded-(--wire-btn-radius) bg-(--wire-input-bg) px-4 py-3 text-base text-(--wire-input-text) focus:outline-none';
const stepTitleClass = 'mb-4 text-lg font-medium';
</script>

<template>
    <div class="space-y-12" data-booking>
        <p v-if="errors.form" :class="errorClass">{{ errors.form }}</p>

        <p v-if="services.length === 0" class="opacity-70">{{ labels.nothing }}</p>

        <div v-else-if="step === 'done'" :class="[panelClass, 'space-y-3']" data-booking-done>
            <div
                class="leading-(--wire-body-leading) [&_a]:text-(--wire-accent) [&_a]:underline [&>p]:m-0"
                v-html="success"
            ></div>
            <p class="font-medium">{{ booked.when }}</p>
            <a :href="booked.manage_url" class="text-(--wire-accent) underline">{{ labels.manage }}</a>
        </div>

        <section v-else-if="step === 'service' || !service" data-booking-step="service">
            <h3 :class="stepTitleClass">{{ labels.choose_service }}</h3>
            <div class="-my-1.5 [&:has(>button:hover)>button:not(:hover)]:opacity-50" data-booking-services>
                <button
                    v-for="option in services"
                    :key="option.id"
                    type="button"
                    class="block w-full cursor-pointer py-1.5 text-left transition-opacity duration-200"
                    @click="chooseService(option.id)"
                >
                    <span
                        class="wire-card grid gap-2 rounded-(--wire-radius) bg-(--wire-card-bg) p-5 text-(--wire-card-text) sm:grid-cols-[1fr_1.4fr] sm:gap-6"
                        :class="{ 'ring-2 ring-(--wire-primary-bg)': serviceId === option.id }"
                    >
                        <span>
                            <span class="block text-lg font-medium">{{ option.title }}</span>
                            <span class="block text-sm opacity-70">
                                {{ option.duration }}<template v-if="option.price"> · {{ option.price }}</template>
                            </span>
                        </span>
                        <span v-if="option.excerpt" class="text-sm leading-(--wire-body-leading) opacity-80">{{
                            option.excerpt
                        }}</span>
                    </span>
                </button>
            </div>
        </section>

        <section v-else-if="step === 'time'" data-booking-step="time">
            <div :class="recapClass">
                <span>{{ service.title }} · {{ service.duration }}</span>
                <button v-if="services.length > 1" type="button" :class="linkClass" @click="goTo('service')">
                    {{ labels.change }}
                </button>
            </div>
            <BookingCalendar
                :title="labels.choose_time ?? ''"
                :labels="labels"
                :view="view"
                :loading="loading"
                :failed="failed"
                :timezone="timezone"
                :selected="slot"
                @month="changeMonth"
                @timezone="changeTimezone"
                @pick="pick"
            />
            <p v-if="errors.time" :class="[errorClass, 'mt-3']">{{ errors.time }}</p>
        </section>

        <section v-else-if="step === 'details'" data-booking-step="details">
            <div :class="recapClass">
                <span>{{ service.title }} · {{ chosenLabel }}</span>
                <button type="button" :class="linkClass" @click="goTo('time')">{{ labels.change }}</button>
            </div>
            <h3 :class="stepTitleClass">{{ labels.your_information }}</h3>
            <form :class="[panelClass, 'grid gap-4 sm:grid-cols-2']" novalidate @submit.prevent="toConfirm">
                <div class="space-y-4">
                    <div>
                        <label for="booking-name" class="mb-1 block text-sm">{{ labels.name }}</label>
                        <input
                            id="booking-name"
                            v-model="details.name"
                            type="text"
                            autocomplete="name"
                            :class="inputClass"
                        />
                        <p v-if="errors.name" :class="[errorClass, 'mt-1']">{{ errors.name }}</p>
                    </div>
                    <div>
                        <label for="booking-email" class="mb-1 block text-sm">{{ labels.email }}</label>
                        <input
                            id="booking-email"
                            v-model="details.email"
                            type="email"
                            autocomplete="email"
                            :class="inputClass"
                        />
                        <p v-if="errors.email" :class="[errorClass, 'mt-1']">{{ errors.email }}</p>
                    </div>
                    <div v-if="phone !== 'off'">
                        <label for="booking-phone" class="mb-1 block text-sm">{{
                            phone === 'required' ? labels.phone : labels.phone_optional
                        }}</label>
                        <input
                            id="booking-phone"
                            v-model="details.phone"
                            type="tel"
                            autocomplete="tel"
                            :class="inputClass"
                        />
                        <p v-if="errors.phone" :class="[errorClass, 'mt-1']">{{ errors.phone }}</p>
                    </div>
                </div>
                <div class="flex flex-col gap-4">
                    <div class="flex flex-1 flex-col">
                        <label for="booking-notes" class="mb-1 block text-sm">{{ labels.notes }}</label>
                        <textarea
                            id="booking-notes"
                            v-model="details.notes"
                            rows="5"
                            :class="[inputClass, 'flex-1 rounded-[min(var(--wire-btn-radius),1.25rem)]']"
                        ></textarea>
                        <p v-if="errors.notes" :class="[errorClass, 'mt-1']">{{ errors.notes }}</p>
                    </div>
                    <button type="submit" :class="[primaryClass, 'w-full']">{{ labels.next }}</button>
                </div>
            </form>
        </section>

        <section v-else data-booking-step="confirm">
            <div :class="recapClass">
                <span>{{ labels.check }}</span>
                <button type="button" :class="linkClass" @click="goTo('details')">{{ labels.change_details }}</button>
            </div>
            <h3 :class="stepTitleClass">{{ labels.confirm }}</h3>
            <form :class="[panelClass, 'space-y-6']" novalidate @submit.prevent="book">
                <dl class="grid gap-x-6 gap-y-3 sm:grid-cols-[9rem_1fr]">
                    <dt class="text-sm opacity-70">{{ labels.service }}</dt>
                    <dd>{{ service.title }}</dd>
                    <dt class="text-sm opacity-70">{{ labels.date_time }}</dt>
                    <dd>{{ chosenLabel }}</dd>
                    <template v-if="service.location">
                        <dt class="text-sm opacity-70">{{ labels.where }}</dt>
                        <dd>{{ service.location }}</dd>
                    </template>
                    <template v-if="service.price">
                        <dt class="text-sm opacity-70">{{ labels.price }}</dt>
                        <dd>{{ service.price }}</dd>
                    </template>
                    <dt class="text-sm opacity-70">{{ labels.name }}</dt>
                    <dd>{{ details.name }}</dd>
                    <dt class="text-sm opacity-70">{{ labels.email }}</dt>
                    <dd>{{ details.email }}</dd>
                    <template v-if="details.phone && phone !== 'off'">
                        <dt class="text-sm opacity-70">{{ labels.phone }}</dt>
                        <dd>{{ details.phone }}</dd>
                    </template>
                    <template v-if="details.notes">
                        <dt class="text-sm opacity-70">{{ labels.note }}</dt>
                        <dd class="whitespace-pre-line">{{ details.notes }}</dd>
                    </template>
                </dl>

                <div class="absolute -left-[9999px]" aria-hidden="true">
                    <label
                        >{{ labels.leave_empty }}
                        <input v-model="details.website" type="text" tabindex="-1" autocomplete="off"
                    /></label>
                </div>

                <div v-if="turnstile" ref="turnstileBox"></div>

                <button type="submit" :class="[primaryClass, 'w-full']" :disabled="busy">
                    {{ busy ? labels.booking : submitLabel }}
                </button>
            </form>
        </section>
    </div>
</template>
