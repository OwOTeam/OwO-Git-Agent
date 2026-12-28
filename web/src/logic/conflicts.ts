import { useLayoutEffect, useRef, useState, type ChangeEvent, type KeyboardEvent } from 'react';
import { api } from '../api/client';
import type {
  ConflictBlock,
  ConflictFile,
  ConflictKind,
  ConflictOverview,
  ConflictSuggestion,
  Project,
  Side,
  Status,
} from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useKept } from '../lib/kept';
import { hasCommandKey } from '../lib/platform';
import { sameContent, useResource } from '../lib/useResource';
import { useAgree } from './agree';
import { useAction, useShell } from './shell';
import { useWriter } from './writer';

/** The conflicted files and what the two sides are. */
export function useConflicts(project: Project, status: Status) {
  const { t } = useI18n();
  const [selected, select] = useState<string | null>(null);
  const paths = status.conflicts.map((entry) => entry.path);
  const overview = useResource(`${project.id}:${status.operation?.step}:${paths.join()}`, () =>
    api.get<ConflictOverview>(`/projects/${project.id}/conflicts`),
  );
  const operation = overview.data?.operation;
  return {
    overview,
    path: selected && paths.includes(selected) ? selected : paths[0],
    select,
    why:
      overview.data &&
      t(`conflict.why_${operation?.kind ?? 'stash'}`, {
        branch: operation?.branch ?? overview.data.ours.name ?? 'HEAD',
        step: operation?.step ?? 1,
        total: operation?.total ?? 1,
      }),
  };
}

export type WholeChoice = 'ours' | 'theirs' | 'as_is';

/** Decisions for one file. Nothing is written before `save`. */
export function useResolver(project: Project, path: string, refresh: () => Promise<void>) {
  const { t, language } = useI18n();
  const { assist, confirm, notify, fail } = useShell();
  const agree = useAgree();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/conflicts`;
  const file = useResource(
    `${project.id}:${path}`,
    () => api.get<ConflictFile>(`${base}/file`, { path }),
    0,
    sameContent,
  );
  // They stay when another file or view is opened, as long as the file is the same.
  const place = `${project.id}:${path}:${file.data?.version}`;
  const [texts, setTexts] = useKept<Record<number, string>>(`conflict:${place}`, {});
  const writer = useWriter(`suggestion:${place}`);
  const [suggestion, setSuggestion] = useKept<ConflictSuggestion | null>(`suggestion:${place}`, null);

  const blocks = (file.data?.segments ?? []).filter((segment) => segment.type === 'conflict');
  const resolve = (name: string, body: object, operation = t('conflict.save')) =>
    run({ name, project, operation }, async () => {
      await api.post(`${base}/resolve`, { path, ...body });
      setTexts({});
      setSuggestion(null);
      await refresh();
      notify({
        tone: 'ok',
        title: t('conflict.resolved', { path }),
        action: {
          label: t('common.undo'),
          run: () => void api.post(`${base}/reopen`, { path }).then(refresh).catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })),
        },
      });
    });
  const suggest = () =>
    run({ name: 'suggest', project, operation: t('conflict.suggest') }, async () => {
      await writer.start(async (show, signal) => {
        const result = await assist<ConflictSuggestion>(project, 'conflict', { path, language }, show, signal);
        if (!result) return;
        setSuggestion(result);
        // Decisions the user already made stay.
        setTexts((old) => ({ ...Object.fromEntries(result.blocks.map((block) => [block.index, block.text])), ...old }));
      });
    });
  return {
    file,
    blocks,
    texts,
    decide: (index: number, text: string | undefined) =>
      setTexts((old) => {
        const { [index]: _, ...rest } = old;
        return text === undefined ? rest : { ...rest, [index]: text };
      }),
    open: blocks.filter((block) => texts[block.index] === undefined).length,
    save: async () => {
      const agreed = await agree({
        title: t('conflict.save_title', { path }),
        lines: [t('conflict.save_text')],
        confirm: t('conflict.save'),
      });
      if (agreed) await resolve('save', { resolution: { texts, version: file.data!.version } });
    },
    /** `label` is what the button said, such as "Keep the version from …". `about` is said instead of what holds for a file. */
    resolveWhole: async (whole: WholeChoice, label: string, about?: { text: string; confirm: string }) => {
      const removes = !about && whole !== 'as_is' && missingSides(file.data?.kind)[whole];
      const agreed = await confirm({
        title: `${label}?`,
        lines: [about?.text ?? t(whole === 'as_is' ? 'conflict.as_is_text' : 'conflict.whole_text')],
        items: [path],
        confirm: about?.confirm ?? t(removes ? 'conflict.delete_file' : whole === 'as_is' ? 'conflict.accept' : 'conflict.whole'),
        danger: removes,
        easy: whole === 'as_is',
      });
      if (agreed) await resolve(whole, { whole, version: file.data?.version || null }, label);
    },
    suggest,
    suggestion,
    suggestionFor: (index: number) => suggestion?.blocks.find((block) => block.index === index),
    suggesting: writer.writing,
    stopSuggesting: writer.stop,
    progress: writer.writing ? t(writer.text ? 'ai.writing' : 'ai.thinking') : null,
    busy,
  };
}

type Decision = string | undefined;

/** One history per block. An empty result is a decision, unlike an open block. */
export class ConflictHistory {
  private readonly versions: Decision[];
  private at = 0;
  private typed?: number;

  constructor(initial?: string) {
    this.versions = [initial];
  }

  write(text: Decision, typed?: number) {
    if (text === this.versions[this.at]) return;
    // Keep a run of keystrokes together, but always give a button its own step.
    if (typed === undefined || this.typed === undefined || typed - this.typed > 500) this.at++;
    this.typed = typed;
    this.versions.length = this.at;
    this.versions.push(text);
    // A block can contain the entire file. Always keep at least the last edit.
    let size = 0;
    for (let i = this.at; i >= 0; i--) {
      size += this.versions[i]?.length ?? 0;
      if (i < this.at - 1 && (size > 1_000_000 || this.at - i > 100)) {
        this.versions.splice(0, i + 1);
        this.at -= i + 1;
        break;
      }
    }
  }

  move(direction: -1 | 1) {
    this.typed = undefined;
    this.at = Math.max(0, Math.min(this.versions.length - 1, this.at + direction));
    return this.versions[this.at];
  }
}

/** React replaces the value for a choice, outside the browser's typing history. */
export function useConflictResult(block: ConflictBlock, text: Decision, onText: (text: Decision) => void) {
  const field = useRef<HTMLTextAreaElement>(null);
  const [history] = useState(() => new ConflictHistory(text));
  // An AI suggestion may arrive while the block is still open.
  useLayoutEffect(() => {
    history.write(text);
  }, [history, text]);
  function choose(next: Decision) {
    history.write(next);
    onText(next);
    field.current?.focus({ preventScroll: true });
  }
  function onChange(event: ChangeEvent<HTMLTextAreaElement>) {
    const { inputType } = event.nativeEvent as InputEvent;
    if (inputType === 'historyUndo' || inputType === 'historyRedo') {
      onText(history.move(inputType === 'historyUndo' ? -1 : 1));
      return;
    }
    const next = keepEndings(event.currentTarget.value, block);
    const typing = inputType === 'insertText' || inputType === 'insertCompositionText';
    history.write(next, typing ? event.timeStamp : undefined);
    onText(next);
  }
  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (!hasCommandKey(event) || event.altKey || event.nativeEvent.isComposing) return;
    const key = event.key.toLowerCase();
    if (key !== 'z' && key !== 'y') return;
    event.preventDefault();
    onText(history.move(key === 'y' || event.shiftKey ? 1 : -1));
  }
  return { choose, input: { field, value: text ?? '', onChange, onKeyDown } };
}

/** The versions offered for one conflict. */
export function choicesFor(block: ConflictBlock, t: Translate) {
  return [
    { id: 'ours', label: t('conflict.use_a'), text: block.ours },
    { id: 'theirs', label: t('conflict.use_b'), text: block.theirs },
    { id: 'both', label: t('conflict.use_both'), text: block.ours + block.theirs },
  ];
}

export function sideTitle(side: Side, t: Translate): string {
  return `${t(`side.${side.role}`)}${side.name ? ` · ${side.name}` : ''}`;
}

/** Which side no longer has the file. */
export function missingSides(kind: ConflictKind | undefined) {
  return {
    ours: kind === 'deleted_by_us' || kind === 'added_by_them' || kind === 'both_deleted',
    theirs: kind === 'deleted_by_them' || kind === 'added_by_us' || kind === 'both_deleted',
  };
}

/** A text field always uses \n. Files with \r\n must not end up mixed. */
export function keepEndings(text: string, block: ConflictBlock): string {
  const windows = (block.ours + block.theirs).includes('\r\n');
  return windows ? text.replace(/\r?\n/g, '\r\n') : text;
}

const CONTEXT_LINES = 3;

/** The lines around a conflict, not the whole file. */
export function nearbyLines(text: string, first: boolean, last: boolean): string {
  const lines = text.replace(/\r?\n$/, '').split('\n');
  const limit = first || last ? CONTEXT_LINES : CONTEXT_LINES * 2;
  if (lines.length <= limit) return lines.join('\n');
  const head = first ? [] : lines.slice(0, CONTEXT_LINES);
  const tail = last ? [] : lines.slice(-CONTEXT_LINES);
  return [...head, '⋯', ...tail].join('\n');
}
