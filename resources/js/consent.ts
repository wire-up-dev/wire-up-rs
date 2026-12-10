type Choice = 'accepted' | 'declined';

interface WireupConsent {
    choice: () => Choice | null;
    accept: () => void;
    decline: () => void;
    open: () => void;
}

declare global {
    interface Window {
        wireupConsent: WireupConsent;
        wireupConsentHeadRan?: boolean;
    }
}

const CONSENT_KEY = 'wireup-consent';
const CONSENT_DAYS = 365;
const ran = new WeakSet<HTMLTemplateElement>();

function storedChoice(): Choice | null {
    try {
        const stored: unknown = JSON.parse(localStorage.getItem(CONSENT_KEY) ?? 'null');

        if (
            stored !== null &&
            typeof stored === 'object' &&
            'choice' in stored &&
            'at' in stored &&
            (stored.choice === 'accepted' || stored.choice === 'declined') &&
            typeof stored.at === 'number' &&
            Date.now() - stored.at < CONSENT_DAYS * 864e5
        ) {
            return stored.choice;
        }
    } catch {
        return null;
    }

    return null;
}

function store(choice: Choice): void {
    try {
        localStorage.setItem(CONSENT_KEY, JSON.stringify({ choice, at: Date.now() }));
    } catch {
        return;
    }
}

async function runTemplate(template: HTMLTemplateElement, target: HTMLElement): Promise<void> {
    ran.add(template);

    for (const node of Array.from(template.content.childNodes)) {
        if (!(node instanceof HTMLScriptElement)) {
            target.appendChild(node.cloneNode(true));
            continue;
        }

        const script = document.createElement('script');
        for (const { name, value } of node.attributes) {
            script.setAttribute(name, value);
        }
        script.text = node.textContent ?? '';

        const blocking = node.hasAttribute('src') && !node.hasAttribute('async') && !node.hasAttribute('defer');
        if (!blocking) {
            target.appendChild(script);
            continue;
        }

        await new Promise<void>((resolve) => {
            script.addEventListener('load', () => resolve());
            script.addEventListener('error', () => resolve());
            target.appendChild(script);
        });
    }
}

function runAccepted(): void {
    if (storedChoice() !== 'accepted') {
        return;
    }

    document.querySelectorAll<HTMLTemplateElement>('head template[data-consent="head"]').forEach((template) => {
        if (!ran.has(template) && !window.wireupConsentHeadRan) {
            window.wireupConsentHeadRan = true;
            void runTemplate(template, document.head);
        }
    });

    document.querySelectorAll<HTMLTemplateElement>('body template[data-consent="body"]').forEach((template) => {
        if (!ran.has(template)) {
            void runTemplate(template, document.body);
        }
    });
}

function forgetAnalyticsCookies(): void {
    const parts = window.location.hostname.split('.');
    const domains = parts.map((_, index) => parts.slice(index).join('.'));

    document.cookie.split(';').forEach((cookie) => {
        const name = cookie.split('=')[0].trim();
        if (!name.startsWith('_ga') && name !== '_gid') {
            return;
        }

        for (const domain of ['', ...domains]) {
            document.cookie = `${name}=; Max-Age=0; path=/${domain ? `; domain=${domain}` : ''}`;
        }
    });
}

function banner(): HTMLElement | null {
    return document.querySelector<HTMLElement>('[data-cookie-consent]');
}

window.wireupConsent = {
    choice: storedChoice,

    accept() {
        store('accepted');
        runAccepted();
    },

    decline() {
        const hadAccepted = storedChoice() === 'accepted';

        store('declined');

        if (hadAccepted) {
            forgetAnalyticsCookies();
            window.location.reload();
        }
    },

    open() {
        window.dispatchEvent(new CustomEvent('wireup-consent-open'));
    },
};

window.addEventListener('wireup-consent-open', () => {
    const element = banner();
    if (element) {
        element.hidden = false;
    }
});

document.addEventListener('click', (event) => {
    const button = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-consent-choice]') : null;
    if (!button) {
        return;
    }

    if (button.dataset.consentChoice === 'accept') {
        window.wireupConsent.accept();
    } else {
        window.wireupConsent.decline();
    }

    const element = banner();
    if (element) {
        element.hidden = true;
    }
});

const element = banner();
if (element && storedChoice() === null) {
    element.hidden = false;
}

runAccepted();

export {};
