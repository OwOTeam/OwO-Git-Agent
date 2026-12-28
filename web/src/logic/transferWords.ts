import { useMemo } from 'react';
import type { Transfer } from '../api/transfers';
import { useI18n } from '../i18n';
import { atMost, hasSyncButton, isLate, largest, segmentsOf, takesLong, timeLeft, uploads, wasCut } from '../lib/transfers';
import type { Notice } from './shell';
import type { Ways } from './transfers';

type Said = Omit<Notice, 'id'>;

/** What the card, the button and the messages say about a transfer. */
export function useTransferWords() {
  const { t, size, span, number } = useI18n();
  return useMemo(() => {
    const join = (...parts: (string | null | false | undefined)[]) => parts.filter(Boolean).join(' · ');
    /** GitHub is called by its name, everything else is "the server". */
    const to = (one: Transfer, key: string) => t(one.remote?.github ? `${key}_github` : key);
    const amountOf = (kind: Transfer['kind'], bytes: number | null) =>
      bytes === null ? null : t(uploads(kind) ? 'transfer.uploaded' : 'transfer.downloaded', { size: size(bytes) });
    const moved = (one: Transfer) => amountOf(one.kind, one.bytes);

    const doing = (one: Transfer) => {
      if (one.stopping && one.step !== 'asking') return t('transfer.stopping');
      switch (one.step) {
        case 'connecting':
        case 'uploading':
        case 'downloading':
        case 'server':
        case 'asking':
          return to(one, `transfer.${one.step}`);
        case 'packing':
          return uploads(one.kind) ? t('transfer.packing') : to(one, 'transfer.packing_there');
        default:
          return t(`transfer.${one.step}`);
      }
    };
    const after = (one: Transfer) => t('transfer.so_far', { time: span(one.running) });
    const operation = (one: Transfer) => t(hasSyncButton(one.kind) ? `sync.${one.kind}` : `transfer.kind_${one.kind}`);
    const item = (one: Transfer) => one.item && one.item.count > 1
      ? t('transfer.submodule_number', { number: number(one.item.number), all: number(one.item.count) })
      : null;

    const success = (last: Transfer | undefined, project: string): Said | null => {
      if (!last?.end) return null;
      if (last.end.outcome === 'arrived') {
        return { tone: 'info', title: t('transfer.arrived'), note: project, text: to(last, 'transfer.arrived_text') };
      }
      // It was over before anybody could see it, so the usual message is enough.
      if (last.running < 1) return null;
      const note = join(
        last.load && t('transfer.commits', { count: last.load.commits }),
        last.bytes !== null && size(last.bytes),
        t('transfer.took', { time: span(last.running) }),
      );
      return { tone: 'ok', title: t(`transfer.done_${last.kind}`, { project }), note };
    };

    /** Only for what was cut off. Everything else has its usual message. */
    const trouble = (last: Transfer, project: string, { again, fetch }: Ways): Said | null => {
      const { kind, end } = last;
      if (!end) return null;
      const verb = uploads(kind) ? 'push' : kind === 'wiki' ? 'fetch' : kind;
      // Other remotes may be finished already. What came from them is not lost.
      const others = end.updated ? t('transfer.others_stay', { count: end.updated }) : t('transfer.unchanged');
      const unchanged = kind === 'publish' ? t('transfer.publish_kept')
        : kind === 'tag' && end.updated ? t('transfer.tags_kept')
        : kind === 'wiki' ? t('transfer.wiki_cleaned')
        : uploads(kind) && end.bytes !== null ? to(last, 'transfer.kept')
        : others;
      const note = join(project, amountOf(kind, end.bytes));
      if (end.outcome === 'stopped') {
        return { tone: 'info', title: t(kind === 'wiki' ? 'transfer.stopped_wiki' : `transfer.stopped_${verb}`), note, text: unchanged };
      }
      if (end.outcome === 'unknown') {
        const action = fetch && { label: t('sync.fetch'), sync: { project: last.project, kind: 'fetch' as const }, run: fetch };
        const text = [t(kind === 'tag' ? 'transfer.tag_unknown' : 'error.push_unconfirmed'),
          kind === 'publish' || (kind === 'tag' && end.updated) ? unchanged : null].filter(Boolean).join(' ');
        return { tone: 'attention', title: t('transfer.unknown'), note: project, text, action, stays: true };
      }
      if (kind === 'submodule' || end.outcome !== 'failed' || !wasCut(last)) return null;
      const reason = t(end.error === 'git_timeout' ? 'transfer.reason_silent' : 'transfer.reason_lost');
      return {
        tone: 'problem',
        title: t(`transfer.failed_${verb}`, { reason }),
        note,
        text: unchanged,
        detail: end.detail,
        foot: again && t(uploads(kind) ? 'transfer.from_start_push' : 'transfer.from_start_fetch'),
        action: again && {
          label: t(`transfer.again_${verb}`),
          sync: kind === 'fetch' || kind === 'pull' || kind === 'push' ? { project: last.project, kind } : undefined,
          run: again,
        },
      };
    };

    const load = (one: Transfer) => {
      if (!one.load) return null;
      const all = t('transfer.load', {
        commits: t('transfer.commits', { count: one.load.commits }),
        files: t('transfer.file_count', { count: one.load.files }),
      });
      const limit = atMost(one);
      return limit === null ? all : t('transfer.at_most', { load: all, size: size(limit) });
    };

    return {
      doing,
      operation,
      /** The heading. Late ones say that nothing comes. */
      title: (one: Transfer) => (isLate(one) ? t('transfer.late', { time: span(one.silent) }) : doing(one)),
      /** For those who hear it: only what has changed, and no number. */
      aloud: (one: Transfer) => (isLate(one) ? t('transfer.late_aloud') : doing(one)),
      about: (one: Transfer, project: string) =>
        join(
          project,
          !hasSyncButton(one.kind) && operation(one),
          item(one),
          one.remote && one.remote.count > 1 &&
            t('transfer.remote', { number: number(one.remote.number), all: number(one.remote.count) }),
          isLate(one) ? moved(one) : after(one),
        ),
      parts: (one: Transfer) =>
        segmentsOf(one.kind).map((name) => (name === 'server' ? to(one, 'transfer.part_server') : t(`transfer.part_${name}`))),
      moved,
      rate: (one: Transfer) => {
        const left = timeLeft(one);
        return join(
          one.speed !== null && t('transfer.speed', { size: size(one.speed) }),
          left !== null && t('transfer.left', { time: span(left) }),
        );
      },
      load,
      largest: (one: Transfer) => {
        const file = largest(one);
        if (!file) return null;
        const name = file.path.split('/').at(-1) ?? file.path;
        return { path: file.path, words: t('transfer.largest', { name, size: size(file.bytes) }) };
      },
      /** What stopping or closing means. */
      hint: (one: Transfer) => {
        if (one.kind === 'submodule') return t('transfer.submodule_running');
        if (one.step === 'files') return t('transfer.settled');
        if (one.stopping || one.step === 'asking') return null;
        if (one.kind === 'publish') return t('transfer.stop_publish_hint');
        if (one.kind === 'tag') return t(one.rehearsal ? 'transfer.stop_tag_preview' : 'transfer.stop_tag_hint');
        if (one.kind === 'wiki') return t('transfer.late_fetch');
        if (isLate(one)) {
          if (one.kind === 'push') return to(one, 'transfer.late_push');
          return t((one.remote?.number ?? 1) > 1 ? 'transfer.late_fetch_others' : 'transfer.late_fetch');
        }
        if (!takesLong(one)) return t(`transfer.goes_on_${one.kind}`);
        return t(one.step === 'hook' ? 'transfer.takes_long_hook' : 'transfer.takes_long');
      },
      stop: (one: Transfer) => t(isLate(one) && hasSyncButton(one.kind) ? `transfer.stop_${one.kind}` : 'transfer.stop'),
      /** In a list of several. */
      figures: (one: Transfer) =>
        one.bytes === null
          ? [after(one)]
          : [size(one.bytes), one.speed === null || isLate(one) ? after(one) : t('transfer.speed', { size: size(one.speed) })],
      /** On the small button. */
      amount: (one: Transfer) => (one.bytes === null ? null : size(one.bytes)),
      success,
      trouble,
      /** For what another window has started: nobody here waits for it. */
      result: (one: Transfer, project: string): Said | null => {
        if (!one.end) return null;
        if (one.end.outcome === 'done' || one.end.outcome === 'arrived') return success(one, project);
        const reason = t(`error.${one.end.error ?? 'unexpected'}`);
        const plain = {
          tone: 'problem', title: reason, project, operation: operation(one), detail: one.end.detail,
          text: one.kind === 'publish' ? t('transfer.publish_kept')
            : one.kind === 'submodule' && one.end.updated ? t('submodules.done', { count: one.end.updated })
            : one.kind === 'tag' && one.end.updated ? t('transfer.tags_kept') : undefined,
        } as const;
        return trouble(one, project, {}) ?? plain;
      },
    };
  }, [t, size, span, number]);
}
