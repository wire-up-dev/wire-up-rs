interface TurnstileApi {
    render: (element: HTMLElement, options: { sitekey: string; callback: (token: string) => void }) => string;
}

let loading: Promise<TurnstileApi | undefined> | null = null;

function api(): TurnstileApi | undefined {
    return (window as unknown as { turnstile?: TurnstileApi }).turnstile;
}

function loadScript(): Promise<TurnstileApi | undefined> {
    const existing = api();
    if (existing) {
        return Promise.resolve(existing);
    }

    return (loading ??= new Promise((resolve) => {
        const script = document.createElement('script');
        script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
        script.async = true;
        script.addEventListener('load', () => resolve(api()));
        script.addEventListener('error', () => resolve(undefined));
        document.head.append(script);
    }));
}

export function renderTurnstile(element: HTMLElement, sitekey: string, callback: (token: string) => void): void {
    void loadScript().then((turnstile) => turnstile?.render(element, { sitekey, callback }));
}
