/** The words of this page's language. The build puts them into the page. */
const texts = JSON.parse(document.querySelector('#texts')!.textContent!) as Record<string, string>;

export function t(key: string, filled: Record<string, string> = {}) {
  const text = texts[key];
  if (text === undefined) throw new Error(`No text for ${key}`);
  return text.replace(/\{(\w+)\}/g, (all, name: string) => filled[name] ?? all);
}

/** Text of a visitor, safe inside HTML. */
export const plain = (text: string) => text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
export const the = <E extends Element = HTMLElement>(selector: string, inside: ParentNode = document) => inside.querySelector<E>(selector)!;
export const isCalm = matchMedia('(prefers-reduced-motion: reduce)').matches;

/** A row of buttons of which one is chosen. */
export function segments(box: HTMLElement, names: string[], pick: (index: number) => void) {
  box.innerHTML = names.map((name, i) => `<button aria-pressed="${!i}">${name}</button>`).join('');
  const all = [...box.children];
  box.addEventListener('click', (e) => {
    const index = all.indexOf((e.target as Element).closest('button')!);
    if (index < 0) return;
    all.forEach((b, i) => b.setAttribute('aria-pressed', String(i === index)));
    pick(index);
  });
}
export const facts = (list: { text: string; more: string; isWarning?: boolean }[]) =>
  `<ul class="facts">${list.map((f) => `<li${f.isWarning ? ' class="warn"' : ''}><span>${f.text}<small>${f.more}</small></span></li>`).join('')}</ul>`;
