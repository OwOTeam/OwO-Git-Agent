import { Copy, LogIn } from 'lucide-react';
import { useEffect, useId, useRef, useState, type ChangeEvent } from 'react';
import { ApiError } from '../api/client';
import type { FeedbackField, FeedbackImpact, FeedbackKind } from '../api/types';
import { useI18n } from '../i18n';
import { useTopWindow } from '../lib/windows';
import { DEVELOPER } from '../logic/about';
import { useCopy } from '../logic/copy';
import {
  FEEDBACK_FIELDS, FEEDBACK_IMPACTS, FEEDBACK_ISSUES, FEEDBACK_KINDS, FEEDBACK_REPO,
  feedbackFieldKey, feedbackRemaining, useFeedback,
} from '../logic/feedback';
import { useKit } from '../parts/kit';
import { OutLink } from '../parts/OutLink';
import { Tick } from '../parts/Tick';
import { useBrings } from '../parts/useBrings';
import { Code } from './code';
import { Prose } from './preview/Prose';
import './feedback/feedback.css';
import { WritingField } from './WritingField';

type State = ReturnType<typeof useFeedback>;

export function Feedback() {
  const { t } = useI18n();
  const { Button, Card, Loading, Problem, Window, names } = useKit();
  const state = useFeedback();
  const panel = useRef<HTMLDivElement>(null);
  const top = useTopWindow();
  const [prompt, setPrompt] = useState<'pending' | 'open' | 'dismissed'>('pending');
  const canPrompt = !top || top.contains(panel.current);
  useEffect(() => {
    if (state.signedOut && prompt === 'pending' && canPrompt) setPrompt('open');
  }, [state.signedOut, prompt, canPrompt]);
  const signIn = (
    <Button kind="primary" icon={LogIn} onClick={state.signIn}>{t('feedback.sign_in')}</Button>
  );
  return (
    <div ref={panel} className={names.stack}>
      {state.signedOut ? (
        <Card title={t('feedback.sign_in_title')}>
          <Email />
          <div className={names.row}>{signIn}</div>
        </Card>
      ) : state.login ? (
        <Card>
          <FeedbackForm state={state} />
        </Card>
      ) : state.githubError ? (
        <Problem error={new ApiError(state.githubError)} onRetry={state.github.reload} />
      ) : (
        <Loading />
      )}
      {state.signedOut && prompt === 'open' && (
        <Window title={t('feedback.sign_in_title')} stays onClose={() => setPrompt('dismissed')} footer={signIn}>
          <Email />
        </Window>
      )}
      {state.preview && <PublicPreview state={state} />}
    </div>
  );
}

function Email() {
  const { t } = useI18n();
  const { IconButton, names } = useKit();
  const copy = useCopy();
  const { email } = DEVELOPER;
  return (
    <div className={names.row}>
      <p>{t('feedback.email')} <OutLink href={`mailto:${email}`}>{email}</OutLink></p>
      <IconButton icon={Copy} label={t('feedback.copy_email')} onClick={() => void copy(email)} />
    </div>
  );
}

function FeedbackForm({ state }: { state: State }) {
  const { t } = useI18n();
  const { Button, Field, Loading, Note, Problem, names } = useKit();
  const { draft, busy, change, attachment, platform, problem, result } = state;
  const bring = useBrings(draft.kind);
  const fields = FEEDBACK_FIELDS[draft.kind];
  const tooLong = feedbackRemaining('title', draft.title) < 0 ||
    fields.some(({ name }) => feedbackRemaining(name, draft.fields[name] ?? '') < 0);
  const error = problem && t(problem.key, { ...problem.values, field: problem.field ? t(feedbackFieldKey(problem.field)) : '' });
  const forField = (field: string) => problem?.field === field ? error : undefined;
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (problem?.field) form.current?.querySelector<HTMLElement>('[aria-invalid=true]')?.focus();
  }, [problem]);
  return (
    <form
      ref={form}
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        if (!tooLong) state.showPreview();
      }}
    >
      <Note><span data-copyable>{t('feedback.destination', { login: state.login!, repo: FEEDBACK_REPO })}</span></Note>
      <Field label={t('feedback.type')}>
        <select
          className={names.input}
          value={draft.kind}
          disabled={Boolean(busy)}
          onChange={(event) => {
            bring({ currentTarget: event.currentTarget.form! });
            change({ kind: event.target.value as FeedbackKind });
          }}
        >
          {FEEDBACK_KINDS.map((kind) => <option key={kind} value={kind}>{t(`feedback.kind_${kind}`)}</option>)}
        </select>
      </Field>
      <TextField name="title" value={draft.title} readOnly={Boolean(busy)} error={forField('title')} onChange={(title) => change({ title })} />
      {fields.map(({ name, optional }) => (
        <TextField
          key={name}
          name={name}
          value={draft.fields[name] ?? ''}
          optional={optional}
          readOnly={Boolean(busy)}
          error={forField(name)}
          onChange={(value) => change({ fields: { ...draft.fields, [name]: value } })}
        />
      ))}
      {draft.kind === 'bug' && (
        <Field label={`${t('feedback.impact')} *`}>
          <select
            required
            aria-label={t('feedback.impact')}
            aria-invalid={Boolean(forField('impact'))}
            className={names.input}
            value={draft.impact}
            disabled={Boolean(busy)}
            onChange={(event) => change({ impact: event.target.value as FeedbackImpact | '' })}
          >
            <option value="">{t('feedback.impact_choose')}</option>
            {FEEDBACK_IMPACTS.map((impact) => <option key={impact} value={impact}>{t(`feedback.impact_${impact}`)}</option>)}
          </select>
          {forField('impact') && <span className="feedback-error" role="alert">{error}</span>}
        </Field>
      )}
      <p className={names.muted}>{t('feedback.required')}</p>
      <label className={names.check}>
        <Tick type="checkbox" checked={draft.attach} busy={Boolean(busy)} onChange={(event) => change({ attach: event.target.checked })} />
        {t('feedback.environment')}
      </label>
      {attachment ? (
        <p className={names.muted}><code className={names.mono}>{attachment}</code></p>
      ) : platform.error ? (
        <Problem error={platform.error} onRetry={platform.reload} />
      ) : (
        <Loading />
      )}
      {problem && (!problem.field || problem.field === 'environment') && (
        <Note>
          <span role="alert">{error}</span>{' '}
          {problem.uncertain && <OutLink href={FEEDBACK_ISSUES}>{t('feedback.check_issues')}</OutLink>}
        </Note>
      )}
      <div className={names.row}>
        <Button kind="primary" type="submit" busy={Boolean(busy)} disabled={tooLong || (draft.attach && !attachment)}>
          {t('feedback.review')}
        </Button>
        {result && <OutLink href={result.url}>{t('feedback.view')}</OutLink>}
      </div>
    </form>
  );
}

interface TextFieldProps {
  name: FeedbackField | 'title';
  value: string;
  optional?: boolean;
  readOnly: boolean;
  error?: string;
  onChange: (value: string) => void;
}

function TextField({ name, value, optional, readOnly, error, onChange }: TextFieldProps) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const hintId = useId();
  const label = t(feedbackFieldKey(name));
  const remaining = feedbackRemaining(name, value);
  const hint = error ?? (remaining <= 100
    ? t(remaining < 0 ? 'feedback.over' : 'feedback.remaining', { count: Math.abs(remaining) })
    : name === 'example' ? t('feedback.example_hint') : undefined);
  const attrs = {
    className: names.input,
    required: !optional,
    readOnly,
    'aria-label': label,
    'aria-describedby': hint ? hintId : undefined,
    'aria-invalid': Boolean(error) || remaining < 0 || undefined,
    value,
    'data-kept': true,
    onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => onChange(event.target.value),
  };
  return (
    <Field
      label={`${label} ${optional ? t('feedback.optional') : '*'}`}
      hint={hint && <span id={hintId} className={error ? 'feedback-error' : undefined} role={error ? 'alert' : undefined}>{hint}</span>}
    >
      {name === 'title' ? <input {...attrs} /> : <WritingField {...attrs} rows={3} />}
    </Field>
  );
}

function PublicPreview({ state }: { state: State }) {
  const { t } = useI18n();
  const { Button, Views, Window, names } = useKit();
  const [view, setView] = useState('rendered');
  const preview = state.preview!;
  const footer = (
    <>
      <Button first onClick={state.closePreview}>{t('common.cancel')}</Button>
      <Button kind="primary" busy={state.busy === 'submit'} onClick={state.publish}>{t('feedback.publish')}</Button>
    </>
  );
  return (
    <Window wide title={t('feedback.public_preview')} stays onClose={state.closePreview} footer={footer}>
      <div className={`${names.stack} feedback-content`}>
        <p data-copyable>{t('feedback.destination', { login: preview.request.login, repo: FEEDBACK_REPO })}</p>
        <Views label={t('feedback.public_preview')} value={view} onChange={setView} options={[
          { id: 'rendered', label: t('feedback.rendered') },
          { id: 'raw', label: t('feedback.markdown') },
        ]} />
        <h3 data-feedback-title data-copyable>{preview.title}</h3>
        {view === 'raw' ? (
          <pre data-feedback-body className={names.raw}><Code text={preview.body} path="feedback.md" /></pre>
        ) : (
          <div data-feedback-body><Prose text={preview.body} /></div>
        )}
        <p className={names.muted}>{t('feedback.public_part')}</p>
      </div>
    </Window>
  );
}
