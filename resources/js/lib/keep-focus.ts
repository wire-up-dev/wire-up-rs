const FOCUSABLE = 'a[href], button, input, select, textarea, summary, [tabindex], [contenteditable="true"]';
const TYPING =
    'textarea, select, [contenteditable="true"], input:not([type="checkbox"], [type="radio"], [type="button"])';
const SETTLE_MS = 60;

interface Place {
    parent: Node;
    previous: Node | null;
    next: Node | null;
}

function usable(element: HTMLElement): boolean {
    return (
        element.tabIndex >= 0 &&
        !element.matches(':disabled') &&
        element.checkVisibility() &&
        !(matchMedia('(pointer: coarse)').matches && element.matches(TYPING))
    );
}

function focusables(scope: Element): HTMLElement[] {
    return [scope, ...scope.querySelectorAll(FOCUSABLE)].filter(
        (element): element is HTMLElement =>
            element instanceof HTMLElement && element.matches(FOCUSABLE) && usable(element),
    );
}

function replacement({ parent, previous, next }: Place): HTMLElement | undefined {
    if ((previous && previous.parentNode !== parent) || (next && next.parentNode !== parent)) {
        return undefined;
    }

    for (
        let node = previous ? previous.nextSibling : parent.firstChild;
        node && node !== next;
        node = node.nextSibling
    ) {
        const [found] = node instanceof Element ? focusables(node) : [];

        if (found) {
            return found;
        }
    }

    return undefined;
}

function nearest(place: Place, main: HTMLElement): HTMLElement {
    const { parent, next } = place;
    const replaced = replacement(place);

    if (replaced) {
        return replaced;
    }

    let scope = parent instanceof HTMLElement ? parent : parent.parentElement;
    let marker = next?.isConnected ? next : null;

    while (scope && scope !== main && main.contains(scope)) {
        const all = focusables(scope);
        const after = marker
            ? all.find(
                  (element) =>
                      marker === element ||
                      (marker!.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
              )
            : undefined;
        const found = after ?? all.at(-1);

        if (found) {
            return found;
        }

        marker = scope;
        scope = scope.parentElement;
    }

    return main;
}

export function keepFocus(): () => void {
    let current: Element | null = null;
    let inMain: Element | null = null;
    let place: Place | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const main = () => document.getElementById('main');

    function restore(): void {
        const target = main();

        current = null;

        if (!target || document.activeElement !== document.body) {
            return;
        }

        if (inMain?.isConnected && target.contains(inMain) && (inMain as HTMLElement).checkVisibility()) {
            (inMain as HTMLElement).focus({ preventScroll: true });
        }

        if (document.activeElement === document.body) {
            (place && target.contains(place.parent) ? nearest(place, target) : target).focus({ preventScroll: true });
        }
    }

    function focused(event: FocusEvent): void {
        current = event.target as Element;

        if (main()?.contains(current)) {
            inMain = current;
            place = null;
        }
    }

    function blurred(event: FocusEvent): void {
        const left = event.target as Element;

        if (event.relatedTarget === null) {
            setTimeout(() => {
                if (current === left && left.isConnected && document.hasFocus()) {
                    current = null;
                }
            });
        }
    }

    const observer = new MutationObserver((records) => {
        for (const { removedNodes, target, previousSibling, nextSibling } of records) {
            const lost = place?.parent ?? inMain;

            if (lost && !lost.isConnected && [...removedNodes].some((node) => node.contains(lost))) {
                place = { parent: target, previous: previousSibling, next: nextSibling };
            }
        }

        if (current && !current.isConnected) {
            clearTimeout(timer);
            timer = setTimeout(restore, SETTLE_MS);
        }
    });

    document.addEventListener('focusin', focused);
    document.addEventListener('focusout', blurred);
    observer.observe(document.body, { childList: true, subtree: true });

    return () => {
        document.removeEventListener('focusin', focused);
        document.removeEventListener('focusout', blurred);
        observer.disconnect();
        clearTimeout(timer);
    };
}
