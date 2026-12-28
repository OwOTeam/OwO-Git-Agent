import { MessagesSquare } from 'lucide-react';
import { useRef, type Ref } from 'react';
import type { SharingLevel, SharingSetting } from '../api/requests';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { sharingChoice } from '../lib/permissions';
import type { useSharing } from '../logic/permissions';
import { useTools } from '../logic/tools';
import { useKit } from '../parts/kit';
import { Unfold } from '../parts/Unfold';
import { useStay } from '../parts/usePress';

type Sharing = ReturnType<typeof useSharing>;

export function AllSharing({ sharing }: { sharing: Sharing }) {
  const { t } = useI18n();
  const { Button, Card, Field, Loading, Problem, names } = useKit();
  const { open } = useTools();
  const { data, busy, error, reload, save } = sharing;
  return (
    <Card title={t('sharing.label')}>
      {error && <Problem error={error} onRetry={reload} />}
      {!data && !error && <Loading />}
      {data && (
        <Field label={t('sharing.all')} hint={t('sharing.charge')}>
          <SharingSelect
            label={t('sharing.all')}
            value={data.all}
            busy={busy}
            disabled={!!error}
            change={(level) => { if (level !== null) void save({ level }); }}
          />
        </Field>
      )}
      <div className={names.row}>
        <Button icon={MessagesSquare} onClick={() => open({ kind: 'visits', asks: true })}>{t('talk_asks.open')}</Button>
      </div>
    </Card>
  );
}

export function ProjectSharing({ sharing, project, label }: { sharing: Sharing; project: Project; label: string }) {
  const { t } = useI18n();
  const { Field, Button } = useKit();
  const { data, busy, error, save } = sharing;
  const select = useRef<HTMLSelectElement>(null);
  if (!data) return null;
  const choice = sharingChoice(project, data);
  const revoke = () => {
    select.current?.focus();
    void save({ project: project.id, level: 'each' });
  };
  return (
    <>
      <Field label={t('sharing.label')}>
        <SharingSelect
          select={select}
          label={`${t('sharing.label')} · ${label}`}
          value={choice.value}
          busy={busy}
          disabled={!!error || choice.disabled}
          title={choice.disabled ? t('permissions.local') : undefined}
          defaultLevel={data.all}
          change={(level) => void save({ project: project.id, level })}
        />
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

const LEVELS: readonly SharingSetting[] = ['first', 'each', 'ask'];

interface SelectProps {
  label: string;
  value: SharingLevel | 'closed' | 'default';
  busy: boolean;
  disabled: boolean;
  change: (level: SharingSetting | null) => void;
  defaultLevel?: SharingLevel;
  title?: string;
  select?: Ref<HTMLSelectElement>;
}

function SharingSelect({ label, value, busy, disabled, change, defaultLevel, title, select }: SelectProps) {
  const { t } = useI18n();
  const { names } = useKit();
  const { attributes, refuses } = useStay<HTMLSelectElement>({ busy, disabled });
  const inherited = defaultLevel && t('sharing.default', { level: t(`sharing.${defaultLevel}`) });
  const selected = value === 'default' ? inherited : value === 'closed' ? t('rule_change.may_not') : t(`sharing.${value}`);
  return (
    <select
      ref={select}
      {...attributes}
      aria-label={label}
      className={names.input}
      value={value}
      title={title ?? selected}
      onChange={(event) => {
        if (refuses) return;
        if (event.target.value === 'default' && defaultLevel) {
          change(null);
          return;
        }
        const level = LEVELS.find((one) => one === event.target.value);
        if (level) change(level);
      }}
    >
      {value === 'closed' && <option value="closed">{t('rule_change.may_not')}</option>}
      {inherited && <option value="default">{inherited}</option>}
      {value === 'read' && <option value="read" disabled>{t('sharing.read')}</option>}
      {LEVELS.map((level) => <option key={level} value={level}>{t(`sharing.${level}`)}</option>)}
    </select>
  );
}
