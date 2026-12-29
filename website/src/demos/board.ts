import { isCalm, plain, t, the } from '../texts';

interface Card { id: number; column: number; title: string; from: string; better?: string }
const COLUMNS = ['idea', 'planned', 'doing', 'review', 'done'];
/** `[…]` marks what becomes a card. A mark such as [WIP] may stand inside. */
const marked = (text: string) => plain(text).replace(/\[((?:\[\w+\]|[^\]])*)\]/g, '<mark>$1</mark>');

/** Sentences become cards. The cards can be moved, and a prepared “AI” gives them better titles. */
export function board() {
  const columns = the('#cols'), feed = the('#feed'), names = the('#names'), collect = the<HTMLButtonElement>('#collect'), rename = the<HTMLButtonElement>('#name');
  const cards: Card[] = [];
  let held = -1;

  feed.innerHTML = [
    [t('board.claude'), marked(t('board.claude_text'))],
    [t('board.codex'), marked(t('board.codex_text'))],
    ['TODO.md', `<code>- [x]</code> <mark>${t('board.todo_done')}</mark><br><code>- [ ]</code> <mark>${t('board.todo_open')}</mark>`],
  ].map(([title, text]) => `<article><h3>${title}</h3>${text}</article>`).join('');

  /** `from` says where new cards come flying from. */
  function show(from: Record<number, DOMRect> = {}) {
    const before = new Map([...columns.querySelectorAll<HTMLElement>('.card')].map((c) => [Number(c.dataset.id), c.getBoundingClientRect()]));
    const arrow = (c: Card, by: number) => COLUMNS[c.column + by] ? `<button data-by="${by}" aria-label="${plain(t('board.move', { card: c.title, column: t(`column.${COLUMNS[c.column + by]}`) }))}">${by < 0 ? '←' : '→'}</button>` : '';
    columns.innerHTML = COLUMNS.map((name, i) => {
      const mine = cards.filter((c) => c.column === i);
      return `<div class="col" data-column="${i}"><h3>${t(`column.${name}`)}<span>${mine.length}</span></h3>${mine.map((c) => `<div class="card" draggable="true" data-id="${c.id}">${plain(c.title)}<small>${plain(t('board.from', { source: c.from }))}</small><div class="mv">${arrow(c, -1)}${arrow(c, 1)}</div></div>`).join('')}</div>`;
    }).join('');
    if (isCalm) return;
    for (const card of columns.querySelectorAll<HTMLElement>('.card')) {
      const id = Number(card.dataset.id), isNew = !before.has(id), old = before.get(id) ?? from[id], place = card.getBoundingClientRect();
      if (old) card.animate([{ transform: `translate(${old.left - place.left}px, ${old.top - place.top}px)`, opacity: isNew ? 0.2 : 1 }, { transform: 'none', opacity: 1 }], { duration: isNew ? 650 : 280, delay: isNew ? id * 70 : 0, fill: 'backwards', easing: 'cubic-bezier(.2,.8,.2,1)' });
    }
  }
  const add = (column: number, title: string, from: string, better?: string) => cards.push({ id: cards.length, column, title, from, better }) - 1;
  const move = (id: number, column: number) => { const card = cards[id]; if (card && COLUMNS[column]) { card.column = column; show(); } };

  collect.addEventListener('click', () => {
    const from: Record<number, DOMRect> = {}, claude = t('board.claude'), marks = [...feed.querySelectorAll('mark')];
    const found: [number, string, string, string?][] = [
      [1, t('card.invoice'), claude, t('card.invoice_ai')], [0, t('card.ebook'), claude, t('card.ebook_ai')], [2, t('card.search'), t('board.codex'), t('card.search_ai')],
      [4, t('board.todo_done'), 'TODO.md'], [1, t('board.todo_open'), 'TODO.md'],
    ];
    found.forEach((card, i) => { from[add(...card)] = marks[i].getBoundingClientRect(); marks[i].classList.add('gone'); });
    show(from);
    collect.disabled = true; collect.textContent = t('board.collected'); rename.disabled = false;
  });

  rename.addEventListener('click', () => {
    const some = cards.filter((c) => c.better && c.title !== c.better);
    names.hidden = false;
    names.innerHTML = `<h3>${t('board.check')}</h3><p class="note">${t('board.check_text')}</p><ul>${some.map((c) => `<li><span>${plain(c.title)}</span><span>→</span><b>${plain(c.better!)}</b></li>`).join('')}</ul><div class="row"><button class="btn act" value="take">${t('board.take')}</button><button class="btn" value="leave">${t('board.leave')}</button></div>`;
    names.querySelector('button')!.focus({ preventScroll: true });
  });
  names.addEventListener('click', (e) => {
    const choice = (e.target as Element).closest('button')?.value;
    if (!choice) return;
    names.hidden = true;
    if (choice === 'take') { for (const c of cards) c.title = c.better ?? c.title; rename.disabled = true; show(); }
    the('#said').focus({ preventScroll: true });
  });

  the<HTMLFormElement>('#talk').addEventListener('submit', (e) => {
    e.preventDefault();
    const input = the<HTMLInputElement>('#said'), text = input.value.trim() || t('board.say_default');
    const column = /\[done\]/i.test(text) ? 4 : /\[WIP\]/i.test(text) ? 2 : /要不要|也许|\bmaybe\b|\bvielleicht\b|\[idea\]/i.test(text) ? 0 : 1;
    const title = text.replace(/\[\w+\]\s*/g, '').replace(/^(以后|下次|回头)再?|^(later|später)\s*:?\s*/i, '').replace(/[。！？!?.]+$/, '') || text;
    show({ [add(column, title[0].toUpperCase() + title.slice(1), t('board.said'))]: input.getBoundingClientRect() });
    input.value = '';
  });

  columns.addEventListener('click', (e) => {
    const button = (e.target as Element).closest<HTMLElement>('[data-by]');
    if (!button) return;
    const id = Number(button.closest<HTMLElement>('.card')!.dataset.id), by = button.dataset.by!;
    move(id, cards[id].column + Number(by));
    const card = the(`[data-id="${id}"]`, columns);
    (card.querySelector<HTMLElement>(`[data-by="${by}"]`) ?? card.querySelector('button'))?.focus({ preventScroll: true });
  });
  const over = (e: Event) => (e.target as Element).closest<HTMLElement>('.col');
  const mark = (column: Element | null) => { for (const c of columns.children) c.classList.toggle('over', c === column); };
  columns.addEventListener('dragstart', (e) => { held = Number((e.target as HTMLElement).dataset.id); e.dataTransfer!.effectAllowed = 'move'; e.dataTransfer!.setData('text/plain', ''); });
  columns.addEventListener('dragover', (e) => { if (held >= 0 && over(e)) { e.preventDefault(); mark(over(e)); } });
  columns.addEventListener('drop', (e) => { e.preventDefault(); if (over(e)) move(held, Number(over(e)!.dataset.column)); });
  columns.addEventListener('dragend', () => { held = -1; mark(null); });
  show();
}
