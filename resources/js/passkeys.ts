type Descriptor = { id: string; type: PublicKeyCredentialType; transports?: AuthenticatorTransport[] };

type RequestOptions = Omit<PublicKeyCredentialRequestOptions, 'challenge' | 'allowCredentials'> & {
    challenge: string;
    allowCredentials?: Descriptor[];
};

export type CreationOptions = Omit<PublicKeyCredentialCreationOptions, 'challenge' | 'user' | 'excludeCredentials'> & {
    challenge: string;
    user: Omit<PublicKeyCredentialUserEntity, 'id'> & { id: string };
    excludeCredentials?: Descriptor[];
};

const toBuffer = (value: string): ArrayBuffer => {
    const base64 = value.replace(/-/g, '+').replace(/_/g, '/');
    const padded = base64.padEnd(Math.ceil(base64.length / 4) * 4, '=');

    return Uint8Array.from(atob(padded), (character) => character.charCodeAt(0)).buffer;
};

const toBase64Url = (buffer: ArrayBuffer): string => {
    let binary = '';

    new Uint8Array(buffer).forEach((byte) => {
        binary += String.fromCharCode(byte);
    });

    return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
};

const descriptors = (list: Descriptor[] = []): PublicKeyCredentialDescriptor[] =>
    list.map((descriptor) => ({ ...descriptor, id: toBuffer(descriptor.id) }));

const wasCancelled = (error: unknown): boolean =>
    error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError');

const credentialJson = (credential: PublicKeyCredential, response: Record<string, string | null>): string =>
    JSON.stringify({
        id: credential.id,
        rawId: toBase64Url(credential.rawId),
        type: credential.type,
        clientExtensionResults: credential.getClientExtensionResults(),
        response,
    });

export const passkeysSupported = (): boolean =>
    typeof window.PublicKeyCredential === 'function' && typeof navigator.credentials?.get === 'function';

export async function createPasskey(options: CreationOptions): Promise<string | null> {
    let credential: Credential | null;

    try {
        credential = await navigator.credentials.create({
            publicKey: {
                ...options,
                challenge: toBuffer(options.challenge),
                user: { ...options.user, id: toBuffer(options.user.id) },
                excludeCredentials: descriptors(options.excludeCredentials),
            },
        });
    } catch (error) {
        if (wasCancelled(error)) {
            return null;
        }

        throw error;
    }

    if (!(credential instanceof PublicKeyCredential)) {
        return null;
    }

    const response = credential.response as AuthenticatorAttestationResponse;

    return credentialJson(credential, {
        clientDataJSON: toBase64Url(response.clientDataJSON),
        attestationObject: toBase64Url(response.attestationObject),
    });
}

export async function getPasskey(
    options: RequestOptions,
    mediation?: CredentialMediationRequirement,
    signal?: AbortSignal,
): Promise<string | null> {
    let credential: Credential | null;

    try {
        credential = await navigator.credentials.get({
            mediation,
            signal,
            publicKey: {
                ...options,
                challenge: toBuffer(options.challenge),
                allowCredentials: descriptors(options.allowCredentials),
            },
        });
    } catch (error) {
        if (wasCancelled(error)) {
            return null;
        }

        throw error;
    }

    if (!(credential instanceof PublicKeyCredential)) {
        return null;
    }

    const response = credential.response as AuthenticatorAssertionResponse;

    return credentialJson(credential, {
        clientDataJSON: toBase64Url(response.clientDataJSON),
        authenticatorData: toBase64Url(response.authenticatorData),
        signature: toBase64Url(response.signature),
        userHandle: response.userHandle ? toBase64Url(response.userHandle) : null,
    });
}

export function startPasskeySignIn(root: HTMLElement): void {
    const form = root.querySelector<HTMLFormElement>('[data-passkey-form]');
    const credentialInput = form?.querySelector<HTMLInputElement>('input[name="credential"]');
    const rememberInput = form?.querySelector<HTMLInputElement>('input[name="remember"]');
    const token = form?.querySelector<HTMLInputElement>('input[name="_token"]')?.value ?? '';
    const button = form?.querySelector<HTMLButtonElement>('button');
    const errorMessage = root.querySelector<HTMLElement>('[data-passkey-error]');

    if (!form || !credentialInput || !rememberInput || !button || !errorMessage || !passkeysSupported()) {
        return;
    }

    root.hidden = false;

    let pendingOptions: Promise<RequestOptions> | null = null;
    let controller: AbortController | null = null;
    let busy = false;

    const options = (): Promise<RequestOptions> =>
        (pendingOptions ??= fetch(form.action + '/options', {
            method: 'POST',
            headers: { Accept: 'application/json', 'X-CSRF-TOKEN': token },
        }).then((response) => {
            if (!response.ok) {
                throw new Error(response.statusText);
            }

            return response.json() as Promise<RequestOptions>;
        }));

    const attempt = (credential: string): void => {
        pendingOptions = null;
        credentialInput.value = credential;
        rememberInput.disabled = !document.querySelector<HTMLInputElement>('input[type="checkbox"][name="remember"]')
            ?.checked;
        form.submit();
    };

    const listen = async (): Promise<void> => {
        controller?.abort();
        const current = new AbortController();
        controller = current;

        if (!(await PublicKeyCredential.isConditionalMediationAvailable?.()) || current.signal.aborted) {
            return;
        }

        const loaded = await options();

        if (current.signal.aborted) {
            return;
        }

        const credential = await getPasskey(loaded, 'conditional', current.signal);

        if (credential) {
            attempt(credential);
        }
    };

    const signIn = async (): Promise<void> => {
        if (busy) {
            return;
        }

        controller?.abort();
        busy = true;
        button.disabled = true;
        errorMessage.hidden = true;

        try {
            const credential = await getPasskey(await options());

            if (credential) {
                attempt(credential);
                return;
            }

            listen().catch(() => undefined);
        } catch {
            pendingOptions = null;
            errorMessage.textContent = errorMessage.dataset.failed ?? '';
            errorMessage.hidden = false;
        } finally {
            busy = false;
            button.disabled = false;
        }
    };

    form.addEventListener('submit', (event) => {
        if (credentialInput.value) {
            return;
        }

        event.preventDefault();
        signIn().catch(() => undefined);
    });

    listen().catch(() => undefined);
}

export function startPasskeyRegistration(root: HTMLElement): void {
    const form = root.querySelector<HTMLFormElement>('[data-passkey-add]');
    const credentialInput = form?.querySelector<HTMLInputElement>('input[name="credential"]');
    const passwordInput = form?.querySelector<HTMLInputElement>('input[name="password"]');
    const token = form?.querySelector<HTMLInputElement>('input[name="_token"]')?.value ?? '';
    const errorMessage = form?.querySelector<HTMLElement>('[data-passkey-error]');
    const supported = passkeysSupported();

    root.querySelector<HTMLElement>('[data-passkey-supported]')?.toggleAttribute('hidden', !supported);
    root.querySelector<HTMLElement>('[data-passkey-unsupported]')?.toggleAttribute('hidden', supported);

    if (!form || !credentialInput || !passwordInput || !errorMessage || !supported) {
        return;
    }

    let busy = false;

    const fail = (message: string | undefined): void => {
        errorMessage.textContent = message ?? errorMessage.dataset.failed ?? '';
        errorMessage.hidden = false;
    };

    form.addEventListener('submit', (event) => {
        if (credentialInput.value !== '') {
            return;
        }

        event.preventDefault();

        if (busy) {
            return;
        }

        busy = true;
        errorMessage.hidden = true;

        fetch(form.action + '/options', {
            method: 'POST',
            headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-CSRF-TOKEN': token },
            body: JSON.stringify({ password: passwordInput.value }),
        })
            .then(async (response) => {
                const body = (await response.json()) as CreationOptions & { errors?: Record<string, string[]> };

                if (!response.ok) {
                    fail(body.errors?.password?.[0]);
                    return;
                }

                const credential = await createPasskey(body);

                if (credential) {
                    credentialInput.value = credential;
                    form.submit();
                }
            })
            .catch((error: unknown) => {
                fail(
                    error instanceof DOMException && error.name === 'InvalidStateError'
                        ? errorMessage.dataset.duplicate
                        : undefined,
                );
            })
            .finally(() => {
                busy = false;
            });
    });
}
