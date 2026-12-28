function keep(event: Event): void {
    event.preventDefault();
    event.stopImmediatePropagation();
}

export function holdStill(frame: HTMLIFrameElement, toggleDark?: () => void): void {
    const inside = frame.contentWindow as (Window & { wireupToggleScheme?: () => void }) | null;

    if (!inside) {
        return;
    }

    inside.document.addEventListener('submit', keep, true);
    inside.document.addEventListener(
        'click',
        (event) => {
            const link = (event.target as Element | null)?.closest?.('a[href]');

            if (link && !link.getAttribute('href')?.startsWith('#')) {
                keep(event);
            }
        },
        true,
    );

    if (toggleDark) {
        inside.wireupToggleScheme = toggleDark;
    }
}
