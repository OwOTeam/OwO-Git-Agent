import { TriangleAlert } from 'lucide-react';
import { useRef, useState } from 'react';
import { useI18n } from '../../i18n';
import { contextAmount, contextLine, contextTone, readContextLimit } from '../../lib/chatContext';
import type { Assistant } from '../../logic/assistant';
import { HoverCard } from '../../parts/HoverCard';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';
import './contextMeter.css';

const PARTS = ['looked_up', 'conversation', 'base', 'other'] as const;

/** A place is kept beside the model while the first answer is coming in. */
export function ContextMeter({ assistant }: { assistant: Assistant }) {
  const words = useI18n();
  const { t, number, percent } = words;
  const { context, contextLimit, model } = assistant;
  const { limit, source } = contextLimit;
  const selection = model.selection;
  if (!context) return <span className="context-meter" aria-hidden />;
  const { total, omitted, breakdown } = context;
  const otherModel = !selection || context.model !== selection.model || context.provider !== selection.provider;
  const summary = contextLine(total, limit, words, true);
  return (
    <span className="context-meter" data-tone={contextTone(total, limit) ?? undefined}>
      <HoverCard
        label={t('chats.context')}
        trigger={(trigger) => (
          <button type="button" className="context-meter__button" aria-label={t('chats.context_button', { summary })} {...trigger}>
            {limit !== null ? (
              <>
                <Bar part={total / limit} />
                <span>{percent(total, limit)}</span>
              </>
            ) : <span>{contextAmount(total, words)}</span>}
          </button>
        )}
      >
        <div className="context-detail" data-tone={contextTone(total, limit) ?? undefined}>
          <strong>{summary}</strong>
          {limit !== null && <Bar part={total / limit} />}
          <dl>
            {PARTS.filter((part) => breakdown[part] > 0).map((part) => (
              <div key={part}>
                <dt>{t(`chats.context_${part}`)}</dt>
                <dd>{number(breakdown[part])}</dd>
              </div>
            ))}
          </dl>
          {omitted > 0 && <p>{t('chats.context_omitted', { count: omitted, number: number(omitted) })}</p>}
          {otherModel && <p>{t('chats.context_model', { model: model.nameOf(context) })}</p>}
          {source !== 'user' && <p>{t(`chats.context_source_${source}`)}</p>}
          {selection && <ContextLimitField key={JSON.stringify(selection)} state={contextLimit} />}
        </div>
      </HoverCard>
    </span>
  );
}

/** The number beside it says the same, so it is only a picture. */
function Bar({ part }: { part: number }) {
  return <span className="context-meter__bar" aria-hidden><span style={{ width: `${Math.min(part, 1) * 100}%` }} /></span>;
}

function ContextLimitField({ state }: { state: Assistant['contextLimit'] }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const input = useRef<HTMLInputElement>(null);
  const [edit, setEdit] = useState<string | null>(null);
  const stored = state.source === 'user' ? state.limit : null;
  const typed = edit ?? stored?.toString() ?? '';
  const limit = readContextLimit(typed);
  const canSave = limit !== null && limit !== stored;
  const save = async (value: number | null) => {
    if (await state.save(value)) {
      if (value === null) input.current?.focus();
      setEdit((current) => current === edit ? null : current);
    }
  };
  return (
    <div className="context-detail__edit">
      <label>
        {t('chats.context_limit')}
        <input
          ref={input}
          className={names.input}
          inputMode="numeric"
          value={typed}
          aria-invalid={Boolean(typed.trim() && limit === null) || undefined}
          onChange={(event) => setEdit(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (!event.repeat && canSave && !state.busy) void save(limit);
          }}
        />
      </label>
      <div className="context-detail__actions">
        <Button type="button" busy={state.busy} disabled={!canSave} onClick={() => void save(limit)}>{t('common.save')}</Button>
        {stored !== null && (
          <Button type="button" kind="quiet" busy={state.busy} onClick={() => void save(null)}>{t('chats.context_clear')}</Button>
        )}
      </div>
    </div>
  );
}

export function ContextWarning({ assistant }: { assistant: Assistant }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const { context, contextLimit, start, answer } = assistant;
  const tone = context && contextTone(context.total, contextLimit.limit);
  return (
    <Unfold>
      {tone && (
        <div className="context-warning" data-tone={tone}>
          <p role="status"><TriangleAlert size={16} aria-hidden />{t('chats.context_warning')}</p>
          <Button type="button" disabled={answer !== null} onClick={start}>{t('chats.context_start')}</Button>
        </div>
      )}
    </Unfold>
  );
}
