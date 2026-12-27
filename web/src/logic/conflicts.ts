import { useState } from 'react';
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
  const resolve = (name: string, body: object) =>
    run(name, async () => {
      await api.post(`${base}/resolve`, { path, ...body });
      setTexts({});
      setSuggestion(null);
      await refresh();
      notify({
        tone: 'ok',
        title: t('conflict.resolved', { path }),
        action: {
          label: t('common.undo'),
          run: () => void api.post(`${base}/reopen`, { path }).then(refresh).catch(fail),
        },
      });
    });
  const suggest = () =>
    run('suggest', async () => {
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
      const agreed = await confirm({
        title: `${label}?`,
        lines: [about?.text ?? t(whole === 'as_is' ? 'conflict.as_is_text' : 'conflict.whole_text')],
        items: [path],
        confirm: about?.confirm ?? t(whole === 'as_is' ? 'conflict.accept' : 'conflict.whole'),
        easy: whole === 'as_is',
      });
      if (agreed) await resolve(whole, { whole, version: file.data?.version || null });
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
