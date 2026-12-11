// Ported from Pan (https://github.com/panphp/pan). MIT License, Copyright (c) Nuno Maduro.

type EventType = 'view' | 'impression' | 'hover' | 'click';

const token = document.querySelector<HTMLMetaElement>('meta[name="pan"]')?.content;

if (token && !navigator.webdriver) {
    let queue: { type: EventType; name: string }[] = [];
    let queueTimeout: number | undefined;
    let impressed: string[] = [];
    let hovered: string[] = [];
    let clicked: string[] = [];

    const commit = (): void => {
        if (queue.length === 0) {
            return;
        }

        const events = queue.slice();
        queue = [];

        navigator.sendBeacon(
            '/pan/events',
            new Blob([JSON.stringify({ path: location.pathname, events, _token: token })], {
                type: 'application/json',
            }),
        );
    };

    const queueCommit = (): void => {
        window.clearTimeout(queueTimeout);
        queueTimeout = window.setTimeout(commit, 1000);
    };

    const send = (event: Event, type: 'hover' | 'click'): void => {
        const element = event.target instanceof Element ? event.target.closest('[data-pan]') : null;
        const name = element?.getAttribute('data-pan');

        if (!name) {
            return;
        }

        const seen = type === 'hover' ? hovered : clicked;
        if (seen.includes(name)) {
            return;
        }

        seen.push(name);
        queue.push({ type, name });
        queueCommit();
    };

    const detectImpressions = (): void => {
        document.querySelectorAll('[data-pan]').forEach((element) => {
            if (element.checkVisibility !== undefined && !element.checkVisibility()) {
                return;
            }

            const name = element.getAttribute('data-pan');
            if (!name || impressed.includes(name)) {
                return;
            }

            impressed.push(name);
            queue.push({ type: 'impression', name });
        });

        queueCommit();
    };

    const start = (): void => {
        queue.push({ type: 'view', name: 'page' });
        detectImpressions();

        new MutationObserver(() => {
            impressed = impressed.filter((name) => document.querySelector(`[data-pan='${name}']`) !== null);
            hovered = hovered.filter((name) => impressed.includes(name));
            clicked = clicked.filter((name) => impressed.includes(name));
            detectImpressions();
        }).observe(document.body, { childList: true, subtree: true, attributes: true });

        document.addEventListener('click', (event) => send(event, 'click'));
        document.addEventListener('mouseover', (event) => send(event, 'hover'));
        window.addEventListener('pagehide', commit);
    };

    if (document.visibilityState === 'visible') {
        start();
    } else {
        const onVisible = (): void => {
            if (document.visibilityState === 'visible') {
                document.removeEventListener('visibilitychange', onVisible);
                start();
            }
        };
        document.addEventListener('visibilitychange', onVisible);
    }
}
