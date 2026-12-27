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
  const invalid = (field: string) => problem?.field === field || undefined;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        if (!tooLong) state.showPreview();
      }}
    >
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
      <TextField name="title" value={draft.title} readOnly={Boolean(busy)} invalid={invalid('title')} onChange={(title) => change({ title })} />
      {fields.map(({ name, optional }) => (
        <TextField
          key={name}
          name={name}
          value={draft.fields[name] ?? ''}
          optional={optional}
          readOnly={Boolean(busy)}
          invalid={invalid(name)}
          onChange={(value) => change({ fields: { ...draft.fields, [name]: value } })}
        />
      ))}
      {draft.kind === 'bug' && (
        <Field label={`${t('feedback.impact')} *`}>
          <select
            required
            aria-label={t('feedback.impact')}
            aria-invalid={invalid('impact')}
            className={names.input}
            value={draft.impact}
            disabled={Boolean(busy)}
            onChange={(event) => change({ impact: event.target.value as FeedbackImpact | '' })}
          >
            <option value="">{t('feedback.impact_choose')}</option>
            {FEEDBACK_IMPACTS.map((impact) => <option key={impact} value={impact}>{t(`feedback.impact_${impact}`)}</option>)}
          </select>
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
      {problem && (
        <Note>
          <span role="alert">{t(problem.key, { ...problem.values, field: problem.field ? t(feedbackFieldKey(problem.field)) : '' })}</span>{' '}
          {problem.uncertain && <OutLink href={FEEDBACK_ISSUES}>{t('feedback.check_issues')}</OutLink>}
        </Note>
      )}
      <div className={names.row}>
        <Button kind="primary" type="submit" busy={Boolean(busy)} disabled={tooLong || (draft.attach && !attachment)}>
          {t('feedback.preview')}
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
  invalid?: boolean;
  onChange: (value: string) => void;
}

function TextField({ name, value, optional, readOnly, invalid, onChange }: TextFieldProps) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const hintId = useId();
  const label = t(feedbackFieldKey(name));
  const remaining = feedbackRemaining(name, value);
  const hint = remaining <= 100
    ? t(remaining < 0 ? 'feedback.over' : 'feedback.remaining', { count: Math.abs(remaining) })
    : name === 'example' ? t('feedback.example_hint') : undefined;
  const attrs = {
    className: names.input,
    required: !optional,
    readOnly,
    'aria-label': label,
    'aria-describedby': hint ? hintId : undefined,
    'aria-invalid': invalid || remaining < 0 || undefined,
    value,
    'data-kept': true,
    onChange: (event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => onChange(event.target.value),
  };
  return (
    <Field
      label={`${label} ${optional ? t('feedback.optional') : '*'}`}
      hint={hint && <span id={hintId}>{hint}</span>}
    >
      {name === 'title' ? <input {...attrs} /> : <WritingField {...attrs} rows={3} />}
    </Field>
  );
}

function PublicPreview({ state }: { state: State }) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const preview = state.preview!;
  const footer = (
    <>
      <Button first onClick={state.closePreview}>{t('common.cancel')}</Button>
      <Button kind="primary" busy={state.busy === 'submit'} onClick={state.publish}>{t('feedback.publish')}</Button>
    </>
  );
  return (
    <Window wide title={t('feedback.public_preview')} stays onClose={state.closePreview} footer={footer}>
      <div className={names.stack}>
        <p>{t('feedback.public_repo', { repo: FEEDBACK_REPO })}</p>
        <p>{t('feedback.public_account', { login: preview.request.login })}</p>
        <p>{t('feedback.public_part')}</p>
        <pre data-feedback-title className={names.raw}>{preview.title}</pre>
        <pre data-feedback-body className={names.raw} tabIndex={0} role="region" aria-label={t('feedback.markdown')}>
          <Code text={preview.body} path="feedback.md" />
        </pre>
      </div>
    </Window>
  );
}
