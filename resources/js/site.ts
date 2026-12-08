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
