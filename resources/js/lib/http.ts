export class ValidationFailed extends Error {
    constructor(public errors: Record<string, string>) {
        super(Object.values(errors)[0] ?? 'Validation failed');
    }
}

function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

export async function postJson<T>(url: string, body: Record<string, unknown>): Promise<T> {
    const response = await fetch(url, {
        method: 'POST',
        headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
        body: JSON.stringify(body),
    });
    const payload = (await response.json()) as T & { errors?: Record<string, string | string[]> };

    if (response.status === 422) {
        const errors: Record<string, string> = {};

        for (const [field, messages] of Object.entries(payload.errors ?? {})) {
            errors[field] = Array.isArray(messages) ? (messages[0] ?? '') : messages;
        }

        throw new ValidationFailed(errors);
    }

    if (!response.ok) {
        throw new Error(response.statusText);
    }

    return payload;
}
