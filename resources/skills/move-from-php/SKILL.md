---
name: move-from-php
description: Use right after a site exported from the PHP version of Wire Up is imported, or when the owner says custom CSS, page styling or scripts stopped working after the move.
---

# Fix custom code after moving from the PHP app

The import copies content, media and settings as they were, so blocks and records render the same. What can break is code the owner wrote against the PHP app's markup. Do this once, after the first import.

1. **Collect the custom code.** Call `get-settings` for `custom_css`, `head_scripts` and `body_scripts`, then read each page's and record's layout `customCss`.
2. **Find PHP-only hooks.** The Rust app renders no Livewire, Alpine or Flux markup, so rules and scripts that rely on them no longer match:
   - Livewire attributes such as `wire:name`, `wire:id`, `wire:key` or `wire:snapshot`, written in CSS as `[wire\:name="pages::page"]`.
   - The Livewire wrapper div. PHP renders `main > div > article` on pages and `main > div > section` on content type lists. Rust renders `main > article` and `main > section`. Record pages are `main > div[data-record]` in both.
   - Alpine attributes such as `x-data`, `x-show` and `[x-cloak]`, and scripts that use `Alpine`, `Livewire`, `livewire:init` or `livewire:navigated`. The Rust site loads each page in full, so `DOMContentLoaded` is enough and listeners for Livewire events can be removed.
   - Flux markup such as `[data-flux-button]`, `[data-flux-icon]`, `ui-disclosure` and `ui-toast`. Buttons carry `.wire-btn`. Accordions are `<details>` inside `.site-accordion`: `[data-flux-accordion-item]`, `[data-flux-accordion-heading]` and `[data-flux-accordion-content]` become `[data-accordion-item]`, `[data-accordion-heading]` and `[data-accordion-content]`.
   - Signed image URLs (`/img/...?signature=`) pasted into CSS or HTML. They were signed with the old site's key and now return 404. Point them at the original file under `/storage/`, such as `/storage/media/photo.jpg`.
3. **Rewrite against stable hooks.** These exist in both apps:
   - `[data-record]`, or `[data-record="<content type key>"]` for one type, for record pages.
   - `article:has(#<anchor>)` for one page, using the id of one of its blocks. This replaces `pages::page` and `pages::home` rules meant for a single page.
   - `[data-block="<block type>"]` and `#<anchor>` for blocks, `[data-site-header]`, `[data-site-footer]` and `[data-site-sidebar]` for the layout, `.wire-prose` for body copy, `.wire-card--<kind>` for cards and `[class*="--wire-heading-size"]` for block headings.
4. **Save each value where it came from.** Use `update-design` for the site CSS and `update-page` for a page's `customCss`. Where no tool can make the change, give the owner the rewritten code and say where to paste it: a record's Custom CSS field in its editor, or the Custom code section of Settings → Integrations for head and body scripts.
5. **Compare with the old site.** Check the home page, one page, one content type list and one record against the PHP site, with `render-page` if it is available. Look for missing backgrounds, spacing and colours.
6. **Tell the owner what changed**, one line per rewritten rule or script.
