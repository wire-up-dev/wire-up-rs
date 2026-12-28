import { usePage } from '@inertiajs/vue3';

export function useClock() {
    const page = usePage<{ twelve_hour?: boolean }>();
    const hourCycle = () => (page.props.twelve_hour === false ? 'h23' : 'h12');

    const time = (date: Date): string =>
        new Intl.DateTimeFormat('en-US', { hour: 'numeric', minute: '2-digit', hourCycle: hourCycle() }).format(date);

    return {
        time,
        timeOfDay: (value: string): string => {
            const [hours, minutes] = value.split(':').map(Number);

            if (hours === 24) {
                return hourCycle() === 'h12' ? 'Midnight' : value;
            }

            return time(new Date(2024, 0, 1, hours, minutes));
        },
        dateTime: (iso: string): string =>
            new Intl.DateTimeFormat('en-US', {
                day: 'numeric',
                month: 'short',
                year: 'numeric',
                hour: 'numeric',
                minute: '2-digit',
                hourCycle: hourCycle(),
            }).format(new Date(iso)),
    };
}
