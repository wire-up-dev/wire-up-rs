let unanswered = (): void => {};

export function whenUnanswered(run: () => void): void {
    unanswered = run;
}

export class ValidationFailed extends Error {
    constructor(public errors: Record<string, string>) {
        super(Object.values(errors)[0] ?? 'Validation failed');
    }
}

export class RequestFailed extends Error {
    constructor(
        public status: number,
        message: string,
    ) {
        super(message);
    }
}

function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

type ErrorPayload = { errors?: Record<string, string | string[]> };

function settle<T>(status: number, statusText: string, payload: T & ErrorPayload): T {
    if (status === 422) {
        const errors: Record<string, string> = {};

        for (const [field, messages] of Object.entries(payload.errors ?? {})) {
            errors[field] = Array.isArray(messages) ? (messages[0] ?? '') : messages;
        }

        throw new ValidationFailed(errors);
    }

    if (status < 200 || status >= 300) {
        throw new RequestFailed(status, statusText || `Request failed (${status})`);
    }

    return payload;
}

export async function sendJson<T>(
    method: string,
    url: string,
    body?: Record<string, unknown>,
    keepalive = false,
): Promise<T> {
    const response = await fetch(url, {
        method,
        keepalive,
        headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
        body: body === undefined ? undefined : JSON.stringify(body),
    }).catch((error: unknown) => {
        unanswered();

        throw error;
    });
    const payload = (await response.json().catch(() => ({}))) as T & ErrorPayload;

    if (response.redirected && !response.ok) {
        throw new RequestFailed(401, response.statusText);
    }

    return settle(response.status, response.statusText, payload);
}

export function getJson<T>(url: string): Promise<T> {
    return sendJson<T>('GET', url);
}

export function postJson<T>(url: string, body: Record<string, unknown>, keepalive = false): Promise<T> {
    return sendJson<T>('POST', url, body, keepalive);
}

export function uploadForm<T>(url: string, form: FormData, onProgress?: (fraction: number) => void): Promise<T> {
    return new Promise((resolve, reject) => {
        const request = new XMLHttpRequest();

        request.open('POST', url);
        request.setRequestHeader('Accept', 'application/json');
        request.setRequestHeader('X-XSRF-TOKEN', xsrfToken());
        request.upload.addEventListener('progress', (event) => {
            if (event.lengthComputable) {
                onProgress?.(event.loaded / event.total);
            }
        });
        request.addEventListener('load', () => {
            let payload: T & ErrorPayload;

            try {
                payload = JSON.parse(request.responseText) as T & ErrorPayload;
            } catch {
                payload = {} as T & ErrorPayload;
            }

            try {
                resolve(settle(request.status, request.statusText, payload));
            } catch (error) {
                reject(error);
            }
        });
        request.addEventListener('error', () => {
            unanswered();
            reject(new Error('The upload was interrupted.'));
        });
        request.send(form);
    });
}
