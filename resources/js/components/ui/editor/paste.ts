const allowedTags = new Set(['P', 'BR', 'UL', 'OL', 'LI', 'A', 'H1', 'H2', 'H3']);

export function cleanPastedHtml(html: string): string {
    const doc = new DOMParser().parseFromString(html, 'text/html');

    const clean = (node: Element) => {
        [...node.children].forEach((element) => {
            clean(element);

            const tag = element.tagName;

            if (/^H[4-6]$/.test(tag)) {
                const heading = doc.createElement('h3');
                heading.append(...element.childNodes);
                element.replaceWith(heading);
            } else if (tag === 'DIV') {
                const paragraph = doc.createElement('p');
                paragraph.append(...element.childNodes);
                element.replaceWith(paragraph);
            } else if (!allowedTags.has(tag)) {
                element.replaceWith(...element.childNodes);
            } else {
                [...element.attributes].forEach((attr) => {
                    if (!(tag === 'A' && attr.name === 'href')) {
                        element.removeAttribute(attr.name);
                    }
                });
            }
        });
    };

    clean(doc.body);

    return doc.body.innerHTML;
}
