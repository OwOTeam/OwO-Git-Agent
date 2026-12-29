import { facts, segments, t, the } from '../texts';

const CASES = [
  { key: 'push', command: 'git push origin main', answer: 'main -> main', isWarning: false },
  { key: 'force', command: 'git push --force origin main', answer: '+ main -> main (forced update)', isWarning: true },
];

/** An agent wants to use Git, and waits for the visitor. */
export function ask() {
  const dialog = the('#dialog'), terminal = the('#term');
  let now = CASES[0];

  function show(end?: 'yes' | 'no') {
    const say = (part: string) => t(`case.${now.key}.${part}`), verb = say('verb');
    const before = `<span class="u">› ${say('you')}</span>\n\n${say('did')}\n\n<span class="d">$</span> ${now.command}\n`;
    if (!end) {
      terminal.innerHTML = `${before}<span class="q">⏸ ${t('ask.waits')}</span>`;
      dialog.innerHTML = `<h3>${t('ask.wants', { verb })}</h3><div class="cmd"><b>git</b> ${now.command.slice(4)}</div><p class="warnline">${say('warn')}</p>${facts([{ text: say('fact'), more: say('fact_text'), isWarning: now.isWarning }])}<div class="row"><button class="btn" data-end="no">${t('ask.no')}</button><button class="btn act" data-end="yes">${t('do.agree', { verb })}</button></div>`;
      return;
    }
    terminal.innerHTML = before + (end === 'yes' ? `<span class="ok">✓ ${t('ask.agreed')}</span>\n${now.answer}\n${say('yes')}` : `<span class="q">✕ ${t('ask.refused')}</span>\n${say('no')}`);
    dialog.innerHTML = `<h3>${t(`ask.${end}_title`)}</h3><p>${t(`ask.${end}_text`)}</p><div class="row"><button class="btn act" data-end="again">${t('ask.repeat')}</button></div>`;
  }

  dialog.addEventListener('click', (e) => {
    const end = (e.target as Element).closest<HTMLElement>('[data-end]')?.dataset.end;
    if (!end) return;
    show(end === 'yes' || end === 'no' ? end : undefined);
    dialog.querySelector('button')?.focus({ preventScroll: true });
  });
  segments(the('#cases'), CASES.map((c) => t(`case.${c.key}`)), (i) => { now = CASES[i]; show(); });
  show();
}
