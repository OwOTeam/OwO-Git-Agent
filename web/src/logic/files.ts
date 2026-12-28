import { useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { ChangeKind, Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { fileLines, readText, stamp, unify } from '../lib/lines';
import { buildTree, findFiles, foldersOf, visibleRows, type TreeRow } from '../lib/tree';
import { sameContent, useResource } from '../lib/useResource';
import { keepsText } from '../lib/unsaved';
import { readFile } from './content';
import { useIgnoredFiles } from './ignored';
import { useAction, useShell } from './shell';

const MOST_HITS = 200;
const OPEN_KEY = 'owo-tree:';

/** The files of a project for the tree next to it. */
export function useFiles(project: Project, opened: string | undefined) {
  const base = `/projects/${project.id}`;
  const list = useResource(
    project.id,
    () => api.get<{ files: string[]; truncated: boolean }>(`${base}/files`),
    15_000,
    sameContent,
  );
  const status = useResource(project.id, () => api.get<Status>(`${base}/status`), 8000, sameContent);
  useChanged(project.id, () => Promise.all([list.reload(), status.reload()]));
  const key = OPEN_KEY + project.id;
  const [open, setOpen] = useState<ReadonlySet<string>>(() => new Set(JSON.parse(localStorage.getItem(key) ?? '[]')));
  const [query, setQuery] = useState('');
  const change = (next: ReadonlySet<string>) => {
    setOpen(next);
    localStorage.setItem(key, JSON.stringify([...next]));
  };
  // The file that is shown can always be found in the tree.
  useEffect(() => {
    if (opened) setOpen((now) => new Set([...now, ...foldersOf(opened)]));
  }, [opened]);

  const files = list.data?.files;
  const left = useIgnoredFiles(project, open);
  // Both lists are read one after the other, so for a moment a file can be in both.
  const ignored = useMemo(() => {
    const known = new Set(files);
    return left.paths.filter((path) => !known.has(path));
  }, [files, left.paths]);
  const tree = useMemo(() => buildTree(files ?? [], ignored), [files, ignored]);
  const rows = useMemo<TreeRow[]>(() => {
    const marked = new Set(ignored);
    if (!query.trim()) return visibleRows(tree, open, marked);
    const all = [...(files ?? []), ...ignored.filter((path) => !path.endsWith('/'))];
    return findFiles(all, query, MOST_HITS).map((path) => ({
      path,
      name: path,
      depth: 0,
      folder: false,
      open: false,
      ignored: marked.has(path),
    }));
  }, [tree, files, ignored, open, query]);

  const { data } = status;
  const marks = useMemo(() => {
    const kinds = new Map<string, ChangeKind>();
    for (const file of [...(data?.staged ?? []), ...(data?.unstaged ?? [])]) kinds.set(file.path, file.kind);
    // A folder shows that something inside of it changed.
    const folders = new Set([...kinds.keys()].flatMap(foldersOf));
    // Only these can be ignored: a rule does nothing to files that Git knows.
    const fresh = new Set([...kinds].flatMap(([path, kind]) => (kind === 'untracked' ? foldersOf(path) : [])));
    return { kinds, folders, fresh };
  }, [data]);
  return {
    list,
    rows,
    marks,
    query,
    setQuery,
    searching: query.trim() !== '',
    toggle: (path: string) => {
      const next = new Set(open);
      if (!next.delete(path)) next.add(path);
      change(next);
    },
    foldAll: () => change(new Set()),
    ignored: left,
  };
}

export type FilesState = ReturnType<typeof useFiles>;

/** Reads and saves a text, wherever it lies. */
export interface TextPlace {
  project: Project;
  /** Different for every text. */
  key: string;
  read: () => Promise<Blob>;
  /** `whole` is the same as two texts. */
  save: (old: string[], fresh: string[], whole: { old: string; fresh: string }) => Promise<unknown>;
  /** Shows what saving would do, and asks. Undoing does not ask again. */
  agree?: (fresh: string) => Promise<boolean>;
  /** Not read again and again, because reading it takes work. */
  still?: boolean;
}

interface Draft {
  /** As it was when editing began. Saving is refused if it is no longer so. */
  original: string;
  text: string;
}

/** Kept when something else is opened, so nothing typed is lost. */
const drafts = new Map<string, Draft>();
export const hasDraft = (key: string) => drafts.has(key);
keepsText(() => drafts.size > 0);

/** Large files are shown but not looked at again every few seconds. */
const SMALL = 1_000_000;
const TOO_LARGE = 8_000_000;

interface Loaded {
  /** Null if it is not text. */
  text: string | null;
  tooLarge: boolean;
  size: number;
  /** Different for every version that was read. */
  version: string;
}

export function useText(place: TextPlace, onSaved: () => Promise<unknown>) {
  const { t } = useI18n();
  const { confirm, notify, fail } = useShell();
  const { busy, run } = useAction();
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  const [small, setSmall] = useState(false);
  const [refused, setRefused] = useState<ApiError | null>(null);
  /** Where the selection begins and ends in the editor. */
  const selection = useRef({ from: 0, to: 0 });
  const file = useResource<Loaded>(
    place.key,
    async () => {
      const blob = await place.read();
      setSmall(blob.size < SMALL);
      const tooLarge = blob.size > TOO_LARGE;
      const bytes = tooLarge ? new ArrayBuffer(0) : await blob.arrayBuffer();
      return { text: tooLarge ? null : readText(bytes), tooLarge, size: blob.size, version: `${blob.size}:${stamp(bytes)}` };
    },
    small && !place.still ? 5000 : 0,
  );
  const draft = drafts.get(place.key);
  const set = (next: Draft | null) => {
    if (next) drafts.set(place.key, next);
    else drafts.delete(place.key);
    setRefused(null);
    redraw();
  };
  const now = file.data?.text ?? null;
  const send = async (from: string, to: string) => {
    const [one, two] = [unify(from), unify(to)];
    await place.save(fileLines(one, one.endsWith('\n')), fileLines(two, one.endsWith('\n')), { old: one, fresh: two });
  };
  const save = () => {
    // The keys work without the button.
    if (busy || !draft || draft.text === unify(draft.original)) return Promise.resolve(false);
    return run({ name: 'save', project: place.project, operation: t('common.save') }, async () => {
      if (place.agree && !(await place.agree(draft.text))) return;
      try {
        await send(draft.original, draft.text);
      } catch (reason) {
        const error = toApiError(reason);
        // Shown next to the text, with a way out, instead of in a message.
        if (error.code !== 'file_changed') throw error;
        setRefused(error);
        return;
      }
      // Whoever went on typing meanwhile has text that is not saved yet.
      const typed = drafts.get(place.key);
      set(typed && typed.text !== draft.text ? { original: draft.text, text: typed.text } : null);
      await Promise.all([file.reload(), onSaved()]);
      const { original, text } = draft;
      notify({
        tone: 'ok',
        title: t('file.saved'),
        action: {
          label: t('common.undo'),
          run: () =>
            void send(text, original)
              .then(() => Promise.all([file.reload(), onSaved()]))
              .catch((error) => fail(error, undefined, { project: place.project.name, operation: t('common.undo') })),
        },
      });
    });
  };
  const changed = draft !== undefined && draft.text !== unify(draft.original);
  return {
    file,
    /** What to show: what was typed, or the file as it is. */
    text: draft?.text ?? (now === null ? null : unify(now)),
    editing: draft !== undefined,
    changed,
    refused,
    busy: busy === 'save',
    canEdit: now !== null,
    start: () => {
      if (now !== null) set({ original: now, text: unify(now) });
    },
    change: (text: string) => {
      if (!draft) return;
      drafts.set(place.key, { ...draft, text });
      redraw();
    },
    select: (from: number, to: number) => {
      selection.current = { from, to };
    },
    selected: () => selection.current,
    save,
    /** Leaves editing. Asks first if something was typed. */
    cancel: async () => {
      if (changed) {
        const agreed = await confirm({
          title: t('file.discard_title'),
          lines: [t('file.discard_text')],
          confirm: t('file.discard'),
          danger: true,
        });
        if (!agreed) return false;
      }
      set(null);
      return true;
    },
    /** After a refusal: what was typed stays, on top of the new version. */
    keepMine: () =>
      // Saving waits for this, or it would be refused once more.
      run(
        { name: 'save', project: place.project, operation: t('file.reload') },
        async () => {
          await file.reload();
          const fresh = await place.read().then((blob) => blob.arrayBuffer()).then(readText);
          const typed = drafts.get(place.key);
          if (typed && fresh !== null) set({ original: fresh, text: typed.text });
        },
        false,
      ),
  };
}

export type TextState = ReturnType<typeof useText>;

export function useProjectFile(project: Project, path: string) {
  return useText(
    {
      project,
      key: `file:${project.id}:${path}`,
      read: () => readFile(project, { path, place: 'folder' }),
      save: (old, fresh) => api.post(`/projects/${project.id}/edit`, { path, first: 1, old, new: fresh }),
    },
    async () => void announce(project.id),
  );
}
