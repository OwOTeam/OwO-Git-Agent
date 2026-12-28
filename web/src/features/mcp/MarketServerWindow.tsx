import { X } from 'lucide-react';
import type { ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { usePrivateProjects } from '../../logic/mcpMarket';
import { useMarketServerForm, type ToolServersState } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { RemoveButton } from './ServerWindow';
import { AllowedTools, Tools } from './Tools';
import { Part, shownOf, Whole } from './words';

/** The settings of a server from the directory. Its command stays as it was shown. */
export function MarketServerWindow({ server, state, onClose }: { server: ToolServer; state: ToolServersState; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, IconButton, Field, Problem, Window, names } = useKit();
  const form = useMarketServerForm(server, state);
  const program = server.reach.kind === 'program';
  const title = t(program ? 'servers.line' : 'servers.url');
  return (
    <Window
      title={server.name}
      onClose={onClose}
      footer={
        <>
          <RemoveButton server={server} state={state} onGone={onClose} />
          {form.tools && <IconButton icon={X} label={t('common.close')} onClick={onClose} />}
          <Button
            kind="primary"
            busy={form.busy}
            disabled={!form.valid}
            onClick={() => void form.save().then((saved) => saved && !form.ran && onClose())}
          >
            {t(form.ran ? 'servers.save' : 'servers.save_settings')}
          </Button>
        </>
      }
    >
      <Field label={t('servers.name')}>
        <input className={names.input} value={form.name} maxLength={60} onChange={(event) => form.setName(event.target.value)} />
      </Field>
      <Part title={title}>
        <Whole label={title} shown={shownOf(server)} />
        <p className={names.muted}>{t('mcp.place_stays')}</p>
      </Part>
      {server.origin!.fields.map(({ name, filled }) => (
        <Field key={name} label={name} hint={t(filled ? 'servers.secret_kept' : 'mcp.key_kept')}>
          <input
            className={names.input}
            type="password"
            autoComplete="off"
            value={form.fields[name] ?? ''}
            placeholder={filled ? '••••••••' : ''}
            onChange={(event) => form.fill(name, event.target.value)}
          />
        </Field>
      ))}
      {program && <PrivateProjects mayUse={form.mayUse} onLet={form.let} />}
      <AllowedTools tools={form.allowed} onForbid={form.forbid} />
      {form.error && <Problem error={form.error} />}
      <Tools tools={form.tools} />
    </Window>
  );
}

/** Where only local models are allowed, a stranger is let in one project at a time. */
function PrivateProjects({ mayUse, onLet }: { mayUse: (project: string) => boolean; onLet: (project: string, inside: boolean) => void }) {
  const { t } = useI18n();
  const { names } = useKit();
  const projects = usePrivateProjects();
  if (projects.length === 0) return null;
  return (
    <fieldset className="mcp-part">
      <legend>{t('mcp.private_projects')}</legend>
      <p className={names.muted}>{t('mcp.private_text')}</p>
      {projects.map(({ id, name }) => (
        <label key={id} className={names.check}>
          <input type="checkbox" checked={mayUse(id)} onChange={(event) => onLet(id, event.target.checked)} />
          <span>{name}</span>
        </label>
      ))}
    </fieldset>
  );
}
