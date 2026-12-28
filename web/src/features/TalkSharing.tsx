import { useRef } from 'react';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { sharingChoice } from '../lib/permissions';
import type { useSharing } from '../logic/permissions';
import { useKit } from '../parts/kit';
import { Tick } from '../parts/Tick';
import { Unfold } from '../parts/Unfold';
import { useStay } from '../parts/usePress';

type Sharing = ReturnType<typeof useSharing>;

export function AllSharing({ sharing }: { sharing: Sharing }) {
  const { t } = useI18n();
  const { Card, Choice, Loading, Problem } = useKit();
  const { data, busy, error, reload, save } = sharing;
  return (
    <Card title={t('sharing.label')}>
      {error && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && (
        <Choice label={t('sharing.all')} hint={t('sharing.model')}>
          <Tick
            type="checkbox"
            role="switch"
            className="switch"
            aria-label={t('sharing.all')}
            checked={data.all}
            busy={busy}
            disabled={!!error}
            onChange={(event) => void save({ allow: event.target.checked })}
          />
        </Choice>
      )}
    </Card>
  );
}

export function ProjectSharing({ sharing, project, label }: { sharing: Sharing; project: Project; label: string }) {
  const { t } = useI18n();
  const { Field, Button, names } = useKit();
  const { data, busy, error, save } = sharing;
  const select = useRef<HTMLSelectElement>(null);
  const choice = data && sharingChoice(project, data);
  const { attributes, refuses } = useStay<HTMLSelectElement>({ busy, disabled: !!error || choice?.disabled });
  if (!choice) return null;
  const revoke = () => {
    select.current?.focus();
    void save({ project: project.id, allow: false });
  };
  return (
    <>
      <Field label={t('sharing.label')}>
        <select
          ref={select}
          {...attributes}
          aria-label={`${t('sharing.label')} · ${label}`}
          className={names.input}
          value={choice.value}
          title={choice.disabled ? t(choice.value ? 'sharing.all' : 'permissions.local') : undefined}
          onChange={(event) => !refuses && void save({ project: project.id, allow: event.target.value === 'allow' })}
        >
          {!choice.value && <option value="">{t('rule_change.may_not')}</option>}
          <option value="ask">{t('sharing.ask')}</option>
          <option value="allow">{t('sharing.allow')}</option>
        </select>
      </Field>
      <Unfold>
        {choice.canStop && (
          <Button busy={busy} disabled={!!error} label={`${t('sharing.stop')} · ${label}`} onClick={revoke}>
            {t('sharing.stop')}
          </Button>
        )}
      </Unfold>
    </>
  );
}
