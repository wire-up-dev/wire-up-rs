import { usePage } from '@inertiajs/vue3';

export function useClock() {
    const page = usePage<{ twelve_hour?: boolean }>();
    const hourCycle = () => (page.props.twelve_hour === false ? 'h23' : 'h12');

    return {
        time: (date: Date): string =>
            new Intl.DateTimeFormat('en-US', { hour: 'numeric', minute: '2-digit', hourCycle: hourCycle() }).format(
                date,
            ),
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
