import { Trash2, TriangleAlert, X } from 'lucide-react';
import { CommandField, WritingField } from '../WritingField';
import type { Reach, ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useServerForm, type ToolServersState } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import { AllowedTools, Tools } from './Tools';

/** Adds a server by hand, or changes one. */
export function ServerWindow({ server, state, onClose }: { server: ToolServer | null; state: ToolServersState; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, IconButton, Choice, Field, Problem, Views, Window, names } = useKit();
  const form = useServerForm(server, state);
  const program = form.kind === 'program';
  const kept = form.hasSecret && form.secret === null;
  return (
    <Window
      title={server?.name ?? t('servers.add')}
      onClose={onClose}
      footer={
        <>
          {server && <RemoveButton server={server} state={state} onGone={onClose} />}
          {form.tools && <IconButton icon={X} label={t('common.close')} onClick={onClose} />}
          <Button kind="primary" busy={form.busy} disabled={!form.valid} onClick={() => void form.save()}>
            {t('servers.save')}
          </Button>
        </>
      }
    >
      <Field label={t('servers.name')}>
        <input className={names.input} value={form.name} maxLength={60} onChange={(event) => form.setName(event.target.value)} />
      </Field>
      <Choice label={t('servers.kind')}>
        <Views
          label={t('servers.kind')}
          value={form.kind}
          options={(['program', 'address'] as Reach['kind'][]).map((id) => ({ id, label: t(`servers.kind_${id}`) }))}
          onChange={(id) => form.setKind(id as Reach['kind'])}
        />
      </Choice>
      <Field label={t(program ? 'servers.line' : 'servers.url')} hint={program ? t('servers.line_hint') : undefined}>
        <CommandField
          className={names.input}
          aria-invalid={Boolean(form.placeError)}
          aria-describedby={form.placeError ? 'server-place-error' : undefined}
          command={program}
          value={form.place}
          spellCheck={false}
          placeholder={program ? 'npx -y @modelcontextprotocol/server-everything' : 'https://…/mcp'}
          onChange={(event) => form.setPlace(event.target.value)}
        />
        {form.placeError && (
          <span className="mcp-why" role="alert" id="server-place-error">
            <TriangleAlert size={16} aria-hidden />{t(form.placeError)}
          </span>
        )}
      </Field>
      <Field label={t(program ? 'servers.variables' : 'servers.token')} hint={t(kept ? 'servers.secret_kept' : program ? 'servers.variables_hint' : 'servers.token_hint')}>
        {program ? (
          <WritingField
            contents="env"
            className={names.input}
            rows={2}
            value={form.secret ?? ''}
            spellCheck={false}
            placeholder={kept ? '••••••••' : 'TOKEN=…'}
            onChange={(event) => form.setSecret(event.target.value)}
          />
        ) : (
          <input
            className={names.input}
            type="password"
            autoComplete="off"
            value={form.secret ?? ''}
            placeholder={kept ? '••••••••' : ''}
            onChange={(event) => form.setSecret(event.target.value)}
          />
        )}
      </Field>
      <AllowedTools tools={form.allowed} onForbid={form.forbid} />
      {form.error && <Problem error={form.error} />}
      <Tools tools={form.tools} />
    </Window>
  );
}

/** Asks first, and closes the window once the server is gone. */
export function RemoveButton({ server, state, onGone }: { server: ToolServer; state: ToolServersState; onGone: () => void }) {
  const { t } = useI18n();
  const { Button } = useKit();
  return (
    <Button
      kind="remove"
      icon={Trash2}
      busy={state.busy === 'remove'}
      onClick={() => void state.remove(server).then((gone) => gone && onGone())}
    >
      {t('servers.remove')}
    </Button>
  );
}
