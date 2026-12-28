import { Check, Eye } from 'lucide-react';
import { useMemo } from 'react';
import type { Desk, DeskEvent, DeskNeed, DeskSpell } from '../../../../api/desks';
import { useI18n } from '../../../../i18n';
import { lookAt } from '../../../../lib/desks';
import { useDeskWords } from '../../../../logic/deskWords';
import { useKit } from '../../../../parts/kit';
import { DeskBox } from '../../../desks/DeskBox';
import { StateTag } from '../../../desks/Marks';
import '../../../desks/desks.css';
import { Wires } from '../../../desks/Wires';
import type { SceneProps } from '../parts';

const NOW = 1_800_000_000;
const TINTS = ['var(--p-ink)', 'var(--p-seat-1)', 'var(--p-seat-2)', 'var(--p-seat-3)'];

/** Four desks: one hands out work, and one of them asks the user something. */
export function DesksScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button } = useKit();
  const isSent = step > 0 || beat > 0;
  const isBusy = step > 0 || beat > 1;
  const isAsking = step > 0 && beat > 0;
  const isOpen = isAsking && beat > 2;
  const desks = useMemo(() => {
    const desk = (id: string, agent: Desk['agent'], model: string, steps: [number, number], more: Partial<DeskSpell> = {}): Desk => ({
      agent,
      id,
      model,
      before: [],
      title: t(`film.desk_${id}`),
      role: null,
      is_helper: false,
      chief: id === 'lead' ? null : 'lead',
      leads: id === 'lead',
      below: 0,
      folder: '',
      branch: null,
      asked: [NOW - 900],
      items: [],
      live: true,
      spells:
        isBusy || id === 'lead'
          ? [{ from: NOW - 900, to: null, state: 'working', doing: { kind: 'thinks' }, step: t(`film.desk_${id}_now`), steps, ...more }]
          : [],
    });
    return [
      desk('lead', 'claude', 'claude-opus-5-6', [2, 5]),
      desk('page', 'claude', 'claude-sonnet-5-6', [1, 4]),
      desk('index', 'codex', 'gpt-5.6-codex', [3, 4], isAsking ? { state: 'your_turn', doing: { kind: 'asks', text: t('film.desk_question') }, step: null } : {}),
      desk('tests', 'claude', 'claude-haiku-5-5', [2, 3]),
    ];
  }, [isBusy, isAsking, t('film.desk_lead')]);
  const words = useDeskWords(desks);
  const needs: DeskNeed[] = isAsking ? [{ who: 'index', from: NOW - 60, to: null, why: 'question', text: t('film.desk_question') }] : [];
  const sent: DeskEvent[] = isSent && !isBusy && !still ? desks.slice(1).map(({ id }) => ({ id: `out ${id}`, at: NOW, kind: 'handed_out', from: 'lead', to: id, title: '' })) : [];
  const asked: DeskEvent[] = isAsking && beat === 1 && !still ? [{ id: 'back', at: NOW, kind: 'asked', from: 'index', to: 'lead', title: '' }] : [];
  return (
    <div className="desks film-desks" data-moving={!still || undefined}>
      {isAsking ? (
        <section className="desk-needs film-in">
          <h2>{t('desks.needs')}</h2>
          <ol>
            <li>
              <b className="desk-number">1</b>
              <p>
                <b>{words.nameOf('index')}</b> <span>{t('film.desk_question')}</span>
              </p>
              <span data-at="answer">
                <Button icon={Eye}>{t('desks.look')}</Button>
              </span>
            </li>
          </ol>
        </section>
      ) : (
        <section className="desk-needs" data-quiet>
          <p>
            <Check size={16} aria-hidden />
            <span>{t('desks.needs_none')}</span>
          </p>
        </section>
      )}
      <div className="desks__floor">
        {desks.map((desk, at) => {
          const look = lookAt(desk, needs, NOW);
          return (
            <DeskBox
              key={desk.id}
              desk={desk}
              look={look}
              words={words}
              name={words.name(desk)}
              nick={words.nick(desk)}
              doing={words.now(look.spell, NOW)}
              sender=""
              age=""
              tint={TINTS[at]!}
              isLead={at === 0}
              isOpen={isOpen && desk.id === 'index'}
              onOpen={() => {}}
            />
          );
        })}
        <Wires lead="lead" team={['page', 'index', 'tests']} events={[]} arrivals={[...sent, ...asked]} replay={null} />
      </div>
      {/* What the program opens beside the desk, without the times and the conversation */}
      {isOpen && (
        <div className="film-question film-in">
          <h3>
            {t('film.desk_index')} <StateTag state="your_turn" />
          </h3>
          <p>{t('film.desk_question')}</p>
        </div>
      )}
    </div>
  );
}
