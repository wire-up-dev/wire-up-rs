<script setup lang="ts">
import { ref } from 'vue';

import { sendJson, ValidationFailed } from '@/lib/http';

import BookingCalendar from './BookingCalendar.vue';
import { shiftMonth, useMonth } from './month';
import { errorClass, primaryClass, secondaryClass, type MoveProps } from './types';

const props = defineProps<MoveProps>();
const labels = props.labels;

const rescheduling = ref(false);
const slot = ref('');
const timezone = ref(props.timezone);
const error = ref('');
const busy = ref(false);

const { view, loading, failed, load } = useMonth(props.slots_url, () => ({}));

function start(): void {
    rescheduling.value = true;
    slot.value = '';
    error.value = '';
    void load(null, timezone.value);
}

function changeMonth(step: number): void {
    slot.value = '';
    void load(shiftMonth(view.value?.month ?? '', step), timezone.value);
}

function changeTimezone(zone: string): void {
    timezone.value = zone;
    slot.value = '';
    void load(view.value?.month ?? null, zone);
}

async function move(): Promise<void> {
    if (busy.value || slot.value === '') {
        return;
    }
    busy.value = true;
    error.value = '';

    try {
        await sendJson('POST', props.move_url, { start: slot.value });
        window.location.reload();
    } catch (failure) {
        error.value =
            failure instanceof ValidationFailed ? (Object.values(failure.errors)[0] ?? '') : (labels.failed ?? '');
        slot.value = '';
        void load(view.value?.month ?? null, timezone.value);
        busy.value = false;
    }
}
</script>

<template>
    <div v-if="rescheduling" class="space-y-6" data-booking-move>
        <BookingCalendar
            :title="labels.pick_new_time ?? ''"
            :labels="labels"
            :view="view"
            :loading="loading"
            :failed="failed"
            :timezone="timezone"
            :selected="slot"
            @month="changeMonth"
            @timezone="changeTimezone"
            @pick="slot = $event"
        />
        <p v-if="error" :class="errorClass">{{ error }}</p>
        <div class="flex flex-wrap gap-3">
            <button type="button" :class="primaryClass" :disabled="slot === '' || busy" @click="move">
                {{ busy ? labels.moving : labels.move_here }}
            </button>
            <button type="button" :class="secondaryClass" @click="rescheduling = false">{{ labels.keep }}</button>
        </div>
    </div>
    <div v-else class="flex flex-wrap gap-3">
        <button type="button" :class="primaryClass" data-booking-start-move @click="start">{{ labels.move }}</button>
        <button type="button" :class="secondaryClass" data-dialog-open="cancel-booking">{{ labels.cancel }}</button>
    </div>
</template>
