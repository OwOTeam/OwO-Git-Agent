import { useMemo, useState } from 'react';
import { api } from '../api/client';
import type { Affected, IgnoreReason, IgnoreRules, NewRule, RuleChoice, RuleFile, RuleTrial } from '../api/ignore';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { waysToIgnore } from '../lib/newRule';
import { sameContent, useResource } from '../lib/useResource';
import { useText } from './files';
import { useAction, useShell, type Question } from './shell';

const ROOT: RuleFile = { place: 'project', path: '.gitignore', text: '' };
const at = (project: Project) => `/projects/${project.id}/ignore`;
const same = (one: RuleFile, two: RuleFile) => one.place === two.place && one.path === two.path;

/** Lines that say something, without empty ones and remarks. */
export const countRules = (text: string) => text.split('\n').filter((line) => line.trim() && !line.startsWith('#')).length;

/** All files with rules. The one at the top is offered even if it is not there yet. */
export function useIgnoreRules(project: Project) {
  const rules = useResource(`rules:${project.id}`, () => api.get<IgnoreRules>(at(project)), 0, sameContent);
  useChanged(project.id, rules.reload);
  const [chosen, choose] = useState<RuleFile>(ROOT);
  const files = useMemo(() => {
    const known = rules.data?.files ?? [];
    return known.some((file) => same(file, ROOT)) ? known : [ROOT, ...known];
  }, [rules.data?.files]);
  const projectFiles = useMemo(() => files.filter((file) => file.place === 'project'), [files]);
  const fixed = useMemo(() => files.filter((file) => file.place !== 'project'), [files]);
  return { rules, projectFiles, fixed, chosen: files.find((file) => same(file, chosen)) ?? files[0]!, choose };
}

/** Says in words what new rules would do. */
export function useEffects() {
  const { t, number } = useI18n();
  const group = (title: string, { paths, count }: Affected) => ({
    title: t(title, { count, number: number(count) }),
    items: count > paths.length ? [...paths, t('ignore.and_more', { number: number(count - paths.length) })] : paths,
  });
  return ({ more, less, kept }: RuleTrial): NonNullable<Question['groups']> => [
    ...(more.count ? [group('ignore.more', more)] : []),
    ...(less.count ? [group('ignore.less', less)] : []),
    ...(kept.count ? [group('ignore.kept', kept)] : []),
  ];
}

/** One file with rules. Before it is saved, Git tries out what would change. */
export function useRuleText(project: Project, file: RuleFile) {
  const { t } = useI18n();
  const { confirm } = useShell();
  const effects = useEffects();
  const { place, path } = file;
  return useText(
    {
      project,
      key: `rules:${project.id}:${place}:${path}`,
      still: true,
      read: async () => {
        const { files } = await api.get<IgnoreRules>(at(project));
        return new Blob([files.find((one) => same(one, file))?.text ?? '']);
      },
      agree: async (text) => {
        const trial = await api.post<RuleTrial>(`${at(project)}/trial`, { place, path, text });
        const groups = effects(trial);
        return confirm({
          title: t('ignore.agree_title'),
          lines: [t(groups.length ? 'ignore.agree_text' : 'ignore.agree_none')],
          groups,
          confirm: t('common.save'),
          easy: true,
        });
      },
      save: (_old, _fresh, whole) => api.put(at(project), { place, path, old: whole.old, new: whole.fresh }),
    },
    async () => void announce(project.id),
  );
}

/** Lets Git forget files that a rule names, after showing which ones. */
export function useForget(project: Project) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const forget = (paths: string[]) =>
    run({ name: 'forget', project, operation: t('ignore.forget') }, async () => {
      const ask = (dry: boolean) => api.post<{ paths: string[] }>(`${at(project)}/untrack`, { paths, dry });
      const { paths: found } = await ask(true);
      const agreed = await confirm({
        title: t('ignore.forget_title'),
        lines: [t('ignore.forget_here'), t('ignore.forget_others'), t('ignore.forget_back')],
        items: found,
        confirm: t('ignore.forget'),
      });
      if (!agreed) return;
      try {
        await ask(false);
        notify({ tone: 'ok', title: t('ignore.forgotten', { count: found.length }) });
      } finally {
        announce(project.id);
      }
    });
  return { busy: busy === 'forget', forget };
}

/** Ignoring something new, where folders end with a slash: how much, by which file, and what that changes. */
export function useIgnoreFile(project: Project, path: string, onDone: () => void) {
  const { t } = useI18n();
  const { notify, fail } = useShell();
  const { busy, run } = useAction();
  const effects = useEffects();
  const [scope, setScope] = useState<NewRule['scope']>(path.endsWith('/') ? 'folder' : 'file');
  const [folder, setFolder] = useState<string | null>(null);
  const [index, setIndex] = useState(0);
  const choices = useResource(`choices:${project.id}:${path}`, () => api.get<RuleChoice[]>(`${at(project)}/choices`, { path }));
  const place = choices.data?.[index];
  const { ways, folders } = waysToIgnore(place?.rules ?? [], folder);
  const rule = ways.find((one) => one.scope === scope) ?? ways[0];
  const trial = useResource(place && rule ? `trial:${place.place}:${place.path}:${rule.rule}` : null, () =>
    api.post<RuleTrial>(`${at(project)}/trial`, { place: place!.place, path: place!.path, text: rule!.text }),
  );
  const save = () =>
    run({ name: 'ignore', project, operation: t('ignore.do') }, async () => {
      if (!place || !rule) return;
      const change = (old: string, fresh: string) =>
        api.put(at(project), { place: place.place, path: place.path, old, new: fresh }).finally(() => announce(project.id));
      await change(place.text, rule.text);
      onDone();
      notify({
        tone: 'ok',
        title: t('ignore.saved', { rule: rule.rule }),
        action: { label: t('common.undo'), run: () => void change(rule.text, place.text).catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })) },
      });
    });
  return {
    choices,
    place,
    ways,
    folders,
    rule,
    index,
    setIndex,
    setScope,
    setFolder,
    trial,
    groups: trial.data && effects(trial.data),
    busy: busy === 'ignore',
    save,
  };
}

/** Why a path is ignored. The reason is null if it is not. */
export function useIgnoreReason(project: Project, path: string) {
  const reason = useResource(`reason:${project.id}:${path}`, () =>
    api.get<{ reason: IgnoreReason | null }>(`${at(project)}/reason`, { path }),
  );
  useChanged(project.id, reason.reload);
  return reason;
}
