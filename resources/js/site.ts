import './consent';
import './pan';

const openers = (dialog: HTMLDialogElement): NodeListOf<HTMLElement> =>
    document.querySelectorAll<HTMLElement>(`[data-dialog-open="${dialog.id}"]`);

const closeDropdowns = (except?: Element): void => {
    document.querySelectorAll<HTMLDetailsElement>('details[data-dropdown][open]').forEach((dropdown) => {
        if (!except || !dropdown.contains(except)) {
            dropdown.open = false;
        }
    });
};

document.addEventListener('click', (event) => {
    const target = event.target;
    if (!(target instanceof Element)) {
        return;
    }

    closeDropdowns(target);

    const opener = target.closest<HTMLElement>('[data-dialog-open]');
    if (opener) {
        const dialog = document.getElementById(opener.dataset.dialogOpen ?? '');
        if (dialog instanceof HTMLDialogElement) {
            dialog.showModal();
            openers(dialog).forEach((button) => button.setAttribute('aria-expanded', 'true'));
        }
        return;
    }

    if (target.closest('[data-dialog-close]')) {
        target.closest('dialog')?.close();
        return;
    }

    if (target instanceof HTMLDialogElement && target.open) {
        target.close();
    }
});

document.addEventListener(
    'close',
    (event) => {
        if (event.target instanceof HTMLDialogElement) {
            openers(event.target).forEach((button) => button.setAttribute('aria-expanded', 'false'));
        }
    },
    true,
);

document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
        closeDropdowns();
    }
});

document.querySelectorAll<HTMLElement>('[data-scroll-spy]').forEach((nav) => {
    const links = [...nav.querySelectorAll<HTMLAnchorElement>('a[data-spy]')];
    const targets = links
        .map((link) => document.getElementById(link.dataset.spy ?? ''))
        .filter((target): target is HTMLElement => target !== null);

    if (targets.length === 0) {
        return;
    }

    const observer = new IntersectionObserver(
        (entries) => {
            entries.forEach((entry) => {
                if (!entry.isIntersecting) {
                    return;
                }
                links.forEach((link) => {
                    if (link.dataset.spy === entry.target.id) {
                        link.setAttribute('aria-current', 'true');
                    } else {
                        link.removeAttribute('aria-current');
                    }
                });
            });
        },
        { rootMargin: '0px 0px -65% 0px' },
    );

    targets.forEach((target) => observer.observe(target));
});

type GalleryState = { items: HTMLElement[]; index: number };

const galleries = new WeakMap<HTMLDialogElement, GalleryState>();

const galleryImages = new Map<string, Promise<boolean>>();

const loadGalleryImage = (url: string): Promise<boolean> => {
    let loaded = galleryImages.get(url);
    if (!loaded) {
        const image = new Image();
        image.src = url;
        loaded = image.decode().then(
            () => true,
            () => {
                galleryImages.delete(url);

                return false;
            },
        );
        galleryImages.set(url, loaded);
    }

    return loaded;
};

const preloadGalleryNeighbours = (state: GalleryState): void => {
    [1, -1].forEach((direction) => {
        const neighbour = state.items[(state.index + direction + state.items.length) % state.items.length];
        if (neighbour && !neighbour.hasAttribute('data-video') && neighbour.dataset.full) {
            void loadGalleryImage(neighbour.dataset.full);
        }
    });
};

const setGalleryLoading = (dialog: HTMLDialogElement, loading: boolean): void => {
    const indicator = dialog.querySelector<HTMLElement>('[data-gallery-loading]');
    indicator?.classList.toggle('hidden', !loading);
    indicator?.classList.toggle('flex', loading);
    dialog.querySelector('[data-gallery-image]')?.classList.toggle('opacity-40', loading);
    dialog.toggleAttribute('data-gallery-busy', loading);
};

const showGalleryCaption = (dialog: HTMLDialogElement, item: HTMLElement): void => {
    const caption = dialog.querySelector<HTMLElement>('[data-gallery-caption]');
    if (caption) {
        caption.textContent = item.dataset.caption ?? '';
        caption.classList.toggle('hidden', !item.dataset.caption);
    }
};

const showGalleryItem = (dialog: HTMLDialogElement): void => {
    const state = galleries.get(dialog);
    const item = state?.items[state.index];
    if (!state || !item) {
        return;
    }

    const image = dialog.querySelector<HTMLImageElement>('[data-gallery-image]');
    const video = dialog.querySelector<HTMLVideoElement>('[data-gallery-video]');
    const isVideo = item.hasAttribute('data-video');
    const full = item.dataset.full ?? '';
    const index = state.index;

    video?.pause();

    if (isVideo && video) {
        setGalleryLoading(dialog, false);
        image?.classList.add('hidden');
        video.classList.remove('hidden');
        video.src = full;
        void video.play().catch(() => undefined);
        showGalleryCaption(dialog, item);
    } else if (image) {
        setGalleryLoading(dialog, true);
        void loadGalleryImage(full).then(() => {
            if (galleries.get(dialog) !== state || state.index !== index) {
                return;
            }

            video?.classList.add('hidden');
            image.src = full;
            image.alt = item.dataset.alt ?? '';
            image.classList.remove('hidden');
            showGalleryCaption(dialog, item);
            setGalleryLoading(dialog, false);
        });
    }

    preloadGalleryNeighbours(state);
};

const stepGallery = (dialog: HTMLDialogElement, direction: number): void => {
    const state = galleries.get(dialog);
    if (!state || state.items.length === 0) {
        return;
    }

    state.index = (state.index + direction + state.items.length) % state.items.length;
    showGalleryItem(dialog);
};

const lightboxImageFor = (opener: HTMLElement): string | undefined => {
    const index = Number(opener.dataset.galleryOpen ?? 0);
    const item =
        opener.closest('[data-gallery]')?.querySelectorAll<HTMLElement>('[data-gallery-item]')[index] ?? opener;

    return item.hasAttribute('data-video') ? undefined : item.dataset.full || undefined;
};

const prefetchLightboxImage = (target: EventTarget | null): void => {
    const opener = target instanceof Element ? target.closest<HTMLElement>('[data-gallery-open]') : null;
    const url = opener ? lightboxImageFor(opener) : undefined;
    if (url) {
        void loadGalleryImage(url);
    }
};

let hoverPrefetch: number | undefined;

document.addEventListener(
    'pointerover',
    (event) => {
        window.clearTimeout(hoverPrefetch);
        hoverPrefetch = window.setTimeout(() => prefetchLightboxImage(event.target), 120);
    },
    { passive: true },
);

document.addEventListener('focusin', (event) => prefetchLightboxImage(event.target));

const openDialogGallery = (): HTMLDialogElement | null =>
    document.querySelector<HTMLDialogElement>('dialog[data-gallery-lightbox][open]');

const activeThumbClasses = ['ring-2', 'ring-(--wire-accent)', 'ring-offset-2'];
const idleThumbClasses = ['opacity-70', 'hover:opacity-100'];

const selectGalleryThumb = (gallery: HTMLElement, thumb: HTMLElement): void => {
    const main = gallery.querySelector<HTMLElement>('[data-gallery-main]');
    const image = gallery.querySelector<HTMLImageElement>('[data-gallery-main-image]');
    if (!main || !image) {
        return;
    }

    main.dataset.galleryOpen = thumb.dataset.galleryThumb ?? '0';
    image.src = thumb.dataset.poster ?? '';
    image.alt = thumb.dataset.alt ?? '';
    gallery.querySelector('[data-gallery-main-play]')?.classList.toggle('hidden', !thumb.hasAttribute('data-video'));

    gallery.querySelectorAll<HTMLElement>('[data-gallery-thumb]').forEach((other) => {
        const active = other === thumb;
        activeThumbClasses.forEach((name) => other.classList.toggle(name, active));
        idleThumbClasses.forEach((name) => other.classList.toggle(name, !active));
    });
};

const loadMoreRecords = async (link: HTMLAnchorElement): Promise<void> => {
    const key = link.dataset.loadMore ?? '';
    if (link.getAttribute('aria-disabled') === 'true') {
        return;
    }
    link.setAttribute('aria-disabled', 'true');

    try {
        const response = await fetch(link.href, { headers: { Accept: 'text/html' } });
        const page = new DOMParser().parseFromString(await response.text(), 'text/html');
        const selector = `[data-collection-items="${CSS.escape(key)}"]`;
        const incoming = page.querySelector(selector);
        const list = document.querySelector(selector);
        if (incoming && list) {
            list.append(...incoming.children);
        }

        const next = page.querySelector<HTMLAnchorElement>(`a[data-load-more="${CSS.escape(key)}"]`);
        if (next) {
            link.href = next.href;
            link.removeAttribute('aria-disabled');
        } else {
            link.closest('[data-load-more-wrapper]')?.remove();
        }
    } catch {
        link.removeAttribute('aria-disabled');
    }
};

const loadMoreObserver = new IntersectionObserver((entries) => {
    entries
        .filter((entry) => entry.isIntersecting && entry.target instanceof HTMLAnchorElement)
        .forEach((entry) => void loadMoreRecords(entry.target as HTMLAnchorElement));
});

document.querySelectorAll('a[data-load-more]').forEach((link) => loadMoreObserver.observe(link));

document.addEventListener('click', (event) => {
    const target = event.target;
    if (!(target instanceof Element)) {
        return;
    }

    const thumb = target.closest<HTMLElement>('[data-gallery-thumb]');
    const thumbGallery = thumb?.closest<HTMLElement>('[data-gallery]');
    if (thumb && thumbGallery) {
        selectGalleryThumb(thumbGallery, thumb);
        return;
    }

    const loadMore = target.closest<HTMLAnchorElement>('a[data-load-more]');
    if (loadMore) {
        event.preventDefault();
        void loadMoreRecords(loadMore);
        return;
    }

    const opener = target.closest<HTMLElement>('[data-gallery-open]');
    const gallery = opener?.closest<HTMLElement>('[data-gallery]');
    const lightbox = gallery?.querySelector<HTMLDialogElement>('dialog[data-gallery-lightbox]');
    if (opener && gallery && lightbox) {
        const items = gallery.querySelectorAll<HTMLElement>('[data-gallery-item]');
        galleries.set(lightbox, {
            items: [...(items.length > 0 ? items : gallery.querySelectorAll<HTMLElement>('[data-gallery-open]'))],
            index: Number(opener.dataset.galleryOpen ?? 0),
        });
        showGalleryItem(lightbox);
        lightbox.showModal();
        document.body.style.overflow = 'hidden';
        return;
    }

    const dialog = target.closest<HTMLDialogElement>('dialog[data-gallery-lightbox]');
    if (dialog && target.closest('[data-gallery-previous]')) {
        stepGallery(dialog, -1);
    } else if (dialog && target.closest('[data-gallery-next]')) {
        stepGallery(dialog, 1);
    }

    const carouselButton = target.closest<HTMLElement>('[data-carousel-previous], [data-carousel-next]');
    const track = carouselButton?.closest('[data-carousel]')?.querySelector<HTMLElement>('[data-carousel-track]');
    if (carouselButton && track) {
        const direction = carouselButton.hasAttribute('data-carousel-next') ? 1 : -1;
        track.scrollBy({ left: direction * track.clientWidth * 0.8, behavior: 'smooth' });
    }

    const copy = target.closest<HTMLButtonElement>('[data-copy-code]');
    const code = copy?.closest('figure')?.querySelector('code');
    if (copy && code) {
        void navigator.clipboard.writeText(code.textContent ?? '');
        copy.textContent = copy.dataset.copiedLabel ?? '';
        window.setTimeout(() => {
            copy.textContent = copy.dataset.copyLabel ?? '';
        }, 1600);
    }
});

document.addEventListener(
    'close',
    (event) => {
        if (event.target instanceof HTMLDialogElement && event.target.matches('[data-gallery-lightbox]')) {
            event.target.querySelector<HTMLVideoElement>('[data-gallery-video]')?.pause();
            document.body.style.overflow = '';
        }
    },
    true,
);

document.addEventListener('keydown', (event) => {
    const dialog = openDialogGallery();
    if (dialog && event.key === 'ArrowLeft') {
        stepGallery(dialog, -1);
    } else if (dialog && event.key === 'ArrowRight') {
        stepGallery(dialog, 1);
    }
});

let swipeStart: { x: number; y: number } | null = null;

document.addEventListener(
    'touchstart',
    (event) => {
        const touch = event.touches[0];
        swipeStart =
            openDialogGallery() && touch && event.touches.length === 1 ? { x: touch.clientX, y: touch.clientY } : null;
    },
    { passive: true },
);

document.addEventListener(
    'touchend',
    (event) => {
        const dialog = openDialogGallery();
        const touch = event.changedTouches[0];
        if (dialog && swipeStart && touch) {
            const distance = touch.clientX - swipeStart.x;
            if (Math.abs(distance) > 50 && Math.abs(distance) > Math.abs(touch.clientY - swipeStart.y)) {
                stepGallery(dialog, distance < 0 ? 1 : -1);
            }
        }
        swipeStart = null;
    },
    { passive: true },
);

let wheelDistance = 0;
let wheelGestureUsed = false;
let wheelGestureEnd: number | undefined;

document.addEventListener(
    'wheel',
    (event) => {
        const dialog = openDialogGallery();
        if (!dialog || event.ctrlKey) {
            return;
        }

        event.preventDefault();
        window.clearTimeout(wheelGestureEnd);
        wheelGestureEnd = window.setTimeout(() => {
            wheelDistance = 0;
            wheelGestureUsed = false;
        }, 200);

        if (wheelGestureUsed) {
            return;
        }

        wheelDistance += Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
        if (Math.abs(wheelDistance) >= 40) {
            stepGallery(dialog, wheelDistance > 0 ? 1 : -1);
            wheelGestureUsed = true;
        }
    },
    { passive: false },
);

const updateCarousel = (carousel: Element): void => {
    const track = carousel.querySelector<HTMLElement>('[data-carousel-track]');
    if (!track) {
        return;
    }

    const previous = carousel.querySelector<HTMLButtonElement>('[data-carousel-previous]');
    const next = carousel.querySelector<HTMLButtonElement>('[data-carousel-next]');
    if (previous) {
        previous.disabled = track.scrollLeft <= 1;
    }
    if (next) {
        next.disabled = Math.ceil(track.scrollLeft + track.offsetWidth) >= track.scrollWidth;
    }
};

document.querySelectorAll('[data-carousel]').forEach((carousel) => {
    carousel.querySelector('[data-carousel-track]')?.addEventListener('scroll', () => updateCarousel(carousel), {
        passive: true,
    });
    updateCarousel(carousel);
});

document.querySelectorAll<HTMLButtonElement>('[data-show-password]').forEach((button) => {
    button.addEventListener('click', () => {
        const input = button.parentElement?.querySelector('input');
        if (input) {
            const shown = input.type === 'password';
            input.type = shown ? 'text' : 'password';
            button.setAttribute('aria-pressed', String(shown));
        }
    });
});

document.querySelectorAll<HTMLElement>('[data-code-boxes]').forEach((code) => {
    const input = code.querySelector('input');
    const boxes = [...code.querySelectorAll('span')];
    const mark = () => {
        const at = Math.min(input?.selectionEnd ?? 0, boxes.length - 1);
        boxes.forEach((box, index) => box.toggleAttribute('data-current', index === at));
    };
    document.addEventListener('selectionchange', mark);
    input?.addEventListener('input', mark);
    input?.addEventListener('focus', mark);
    mark();
});

const passkeySignIn = document.querySelector<HTMLElement>('[data-passkey-sign-in]');

const passkeyRegister = document.querySelector<HTMLElement>('[data-passkey-register]');

const bookingIslands = document.querySelectorAll<HTMLElement>('[data-booking-island]');

if (bookingIslands.length > 0) {
    import('./booking').then(({ mountBookings }) => mountBookings(bookingIslands)).catch(() => undefined);
}

if (passkeyRegister) {
    import('./passkeys')
        .then(({ startPasskeyRegistration }) => startPasskeyRegistration(passkeyRegister))
        .catch(() => undefined);
}

document.querySelectorAll<HTMLDialogElement>('dialog[data-dialog-autoopen]').forEach((dialog) => dialog.showModal());

if (passkeySignIn) {
    import('./passkeys').then(({ startPasskeySignIn }) => startPasskeySignIn(passkeySignIn)).catch(() => undefined);
}

interface TurnstileApi {
    render: (element: HTMLElement, options: { sitekey: string }) => string;
}

const turnstileWidgets = document.querySelectorAll<HTMLElement>('[data-turnstile]');

if (turnstileWidgets.length > 0) {
    const script = document.createElement('script');
    script.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
    script.async = true;
    script.addEventListener('load', () => {
        const turnstile = (window as unknown as { turnstile?: TurnstileApi }).turnstile;
        turnstileWidgets.forEach((widget) => {
            turnstile?.render(widget, { sitekey: widget.dataset.sitekey ?? '' });
        });
    });
    document.head.append(script);
}

document.addEventListener('submit', (event) => {
    const form = event.target;
    if (!(form instanceof HTMLFormElement) || !form.hasAttribute('data-site-form')) {
        return;
    }

    form.querySelectorAll<HTMLButtonElement>('button[data-sending]').forEach((button) => {
        button.disabled = true;
        button.textContent = button.dataset.sending ?? button.textContent;
    });
});
