import { ref } from 'vue';

export const announcement = ref('');

export function announce(message: string): void {
    announcement.value = message;
}
