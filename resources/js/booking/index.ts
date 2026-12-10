import { createApp } from 'vue';

import BookingMove from './BookingMove.vue';
import BookingWizard from './BookingWizard.vue';
import type { BookProps, MoveProps } from './types';

export function mountBookings(islands: NodeListOf<HTMLElement>): void {
    islands.forEach((island) => {
        const props: unknown = JSON.parse(island.dataset.props ?? '{}');

        if (island.dataset.bookingIsland === 'move') {
            createApp(BookingMove, props as MoveProps & Record<string, unknown>).mount(island);
        } else {
            createApp(BookingWizard, props as BookProps & Record<string, unknown>).mount(island);
        }
    });
}
