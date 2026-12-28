import { useRef, useState } from 'react';
import { api, toApiError } from '../api/client';
import type {
  FeedbackDraft, FeedbackField, FeedbackImpact, FeedbackKind, FeedbackPlatform, FeedbackPreview,
  FeedbackRequest, FeedbackResult,
} from '../api/types';
import { useI18n, type Values } from '../i18n';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import { build, version } from '../lib/version';
import { REPOSITORY } from './about';
import { useShell } from './shell';
import { useGitHubAccount } from './signing';

export const FEEDBACK_REPO = REPOSITORY.slice('https://github.com/'.length);
export const FEEDBACK_ISSUES = `${REPOSITORY}/issues`;
export const FEEDBACK_KINDS = ['bug', 'feature', 'docs', 'other'] as const;
export const FEEDBACK_IMPACTS = ['data_loss', 'blocked', 'minor'] as const;
export const FEEDBACK_FIELDS: Record<FeedbackKind, { name: FeedbackField; optional?: boolean }[]> = {
  bug: [{ name: 'happened' }, { name: 'reproduce' }, { name: 'expected', optional: true }],
  feature: [{ name: 'wanted' }, { name: 'example' }, { name: 'workaround', optional: true }],
  docs: [{ name: 'location' }, { name: 'problem' }, { name: 'suggestion', optional: true }],
  other: [{ name: 'content' }],
};

const TITLE_LIMIT = 240;
const FIELD_LIMIT = 8000;

export function feedbackRemaining(field: FeedbackField | 'title', text: string) {
  return (field === 'title' ? TITLE_LIMIT : FIELD_LIMIT) - [...text].length;
}

export const feedbackFieldKey = (name: string) => name === 'title' ? 'feedback.summary' : `feedback.${name}`;

interface KeptDraft {
  kind: FeedbackKind;
  title: string;
  fields: FeedbackDraft['fields'];
  impact: FeedbackImpact | '';
  attach: boolean;
}

const EMPTY: KeptDraft = { kind: 'bug', title: '', fields: {}, impact: '', attach: true };
const signInNeeded = (code?: string | null) => code === 'github_signed_out' || code === 'github_token_rejected';
const readPlatform = () => api.get<FeedbackPlatform>('/feedback');
const names = new Set([
  'title', 'environment', 'impact', ...Object.values(FEEDBACK_FIELDS).flat().map(({ name }) => name),
]);

interface FeedbackProblem {
  key: string;
  field?: string;
  values?: Values;
  uncertain?: boolean;
}

function feedbackProblem(error: unknown, publishing: boolean): FeedbackProblem {
  const { code, detail } = toApiError(error);
  if (code === 'bad_request' || code === 'github_invalid') {
    const [reason, field, over] = detail.split(':');
    if (field && reason && names.has(field) && ['required', 'secret', 'long'].includes(reason)) {
      return { key: `feedback.field_${reason}`, field, values: { over: Number(over) || 0 } };
    }
  }
  if (detail === 'issues_disabled') return { key: 'feedback.issues_disabled' };
  if (publishing && (detail === 'unconfirmed' || ['service_unreachable', 'unexpected', 'io_failed'].includes(code))) {
    return { key: 'feedback.unconfirmed', uncertain: true };
  }
  const byCode: Record<string, string> = {
    github_refused: 'feedback.refused',
    github_not_found: 'feedback.not_found',
    github_rate_limited: 'feedback.rate_limited',
    github_unreachable: 'feedback.offline',
    service_unreachable: 'feedback.offline',
    github_invalid: 'feedback.rejected',
  };
  return { key: byCode[code] ?? 'feedback.failed' };
}

type Preview = FeedbackPreview & { request: FeedbackRequest };

export function useFeedback() {
  const { language, t } = useI18n();
  const { settings, openSettings, notify } = useShell();
  const github = useGitHubAccount();
  const [lostLogin, setLostLogin] = useState(false);
  const [prompt, setPrompt] = useState(false);
  const login = lostLogin ? undefined : github.data?.account?.login;
  const signedOut = lostLogin || Boolean(github.data && !login && (!github.data.error || signInNeeded(github.data.error)));
  const platform = useResource(login ? 'feedback-platform' : null, readPlatform);
  const [draft, setDraft] = useKept('feedback', EMPTY);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [problem, setProblem] = useState<FeedbackProblem>();
  const [result, setResult] = useState<FeedbackResult>();
  const [busy, setBusy] = useState<'preview' | 'submit'>();
  const working = useRef(false);
  const environment = { version, build, interface: settings.interface, language };
  const attachment = platform.data && `${version} (build ${build}) · ${platform.data.system} ${platform.data.arch} · ${environment.interface} · ${language}`;

  const act = async (step: 'preview' | 'submit', action: () => Promise<void>) => {
    if (working.current) return;
    working.current = true;
    setBusy(step);
    setProblem(undefined);
    try {
      await action();
    } catch (error) {
      setPreview(null);
      if (signInNeeded(toApiError(error).code)) {
        setLostLogin(true);
        setPrompt(true);
      } else setProblem(feedbackProblem(error, step === 'submit'));
    } finally {
      working.current = false;
      setBusy(undefined);
    }
  };

  const change = (part: Partial<KeptDraft>) => {
    setDraft((old) => ({ ...old, ...part }));
    setResult(undefined);
    if (!problem?.uncertain) setProblem(undefined);
  };

  const showPreview = () => {
    if (signedOut) return setPrompt(true);
    if (!login || (draft.attach && !attachment)) return;
    const fields = Object.fromEntries(FEEDBACK_FIELDS[draft.kind].map(({ name }) => [name, draft.fields[name]]));
    const request: FeedbackRequest = {
      login,
      draft: {
        kind: draft.kind,
        title: draft.title,
        fields,
        impact: draft.kind === 'bug' ? draft.impact || undefined : undefined,
        environment: draft.attach ? environment : undefined,
      },
    };
    void act('preview', async () => {
      const made = await api.postOnce<FeedbackPreview>('/feedback/preview', request.draft);
      setPreview({ ...made, request });
    });
  };

  const publish = () => {
    if (!preview) return;
    void act('submit', async () => {
      const made = await api.postOnce<FeedbackResult>('/feedback', preview.request);
      setDraft(EMPTY);
      setPreview(null);
      setResult(made);
      notify({ tone: 'ok', title: t('feedback.submitted') });
    });
  };

  return {
    github, login, signedOut, platform, attachment, draft, change, busy, preview, problem, result,
    githubError: github.error?.code ?? github.data?.error,
    prompt, closePrompt: () => setPrompt(false),
    signIn: () => openSettings('signing', 'github'),
    showPreview, publish,
    closePreview: () => {
      if (!working.current) setPreview(null);
    },
  };
}
