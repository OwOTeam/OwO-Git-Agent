import { Plus, Trash2, X } from 'lucide-react';
import { useState } from 'react';
import type { Reach, ToolServer } from '../../api/types';
import { useI18n } from '../../i18n';
import { useServerForm, useToolServers } from '../../logic/servers';
import { useKit } from '../../parts/kit';
import '../chats/chats.css';

type State = ReturnType<typeof useToolServers>;

/** MCP servers, whose tools the model may use for an answer. */
export function ToolServers() {
  const { t } = useI18n();
  const { Button, Card, Problem, names } = useKit();
  const state = useToolServers();
  const { list } = state;
  const [open, setOpen] = useState<ToolServer | 'new' | null>(null);
  return (
    <Card title={t('servers.title')}>
      <p className={names.muted}>{t('servers.text')}</p>
      {list.error && !list.data && <Problem error={list.error} onRetry={list.reload} />}
      {list.data && list.data.length > 0 && (
        <ul className="usage-list" aria-label={t('servers.title')}>
          {list.data.map((server) => (
            <li key={server.id}>
              <span className="usage-list__text">
                <strong>{server.name}</strong>
                <span className={names.muted}>{server.reach.kind === 'program' ? server.reach.line : server.reach.url}</span>
              </span>
              <input
                type="checkbox"
                role="switch"
                className="switch"
                aria-label={t('servers.use', { name: server.name })}
                checked={server.on}
                disabled={state.busy === 'turn'}
                onChange={(event) => void state.turn(server, event.target.checked)}
              />
              <Button label={t('services.set_up_one', { name: server.name })} onClick={() => setOpen(server)}>
                {t('services.set_up')}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className={names.row}>
        <Button icon={Plus} onClick={() => setOpen('new')}>
          {t('servers.add')}
        </Button>
      </div>
      {open && <ServerWindow server={open === 'new' ? null : open} state={state} onClose={() => setOpen(null)} />}
    </Card>
  );
}

function ServerWindow({ server, state, onClose }: { server: ToolServer | null; state: State; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Choice, Field, IconButton, Problem, Views, Window, names } = useKit();
  const form = useServerForm(server, state.list.reload);
  const program = form.kind === 'program';
  const kept = form.hasSecret && form.secret === null;
  return (
    <Window
      title={server?.name ?? t('servers.add')}
      onClose={onClose}
      footer={
        <>
          {server && (
            <Button
              kind="remove"
              icon={Trash2}
              busy={state.busy === 'remove'}
              onClick={() => void state.remove(server).then((gone) => gone && onClose())}
            >
              {t('servers.remove')}
            </Button>
          )}
          {form.tools && <Button onClick={onClose}>{t('common.close')}</Button>}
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
        <input
          className={names.input}
          value={form.place}
          spellCheck={false}
          placeholder={program ? 'npx -y @modelcontextprotocol/server-everything' : 'https://…/mcp'}
          onChange={(event) => form.setPlace(event.target.value)}
        />
      </Field>
      <Field label={t(program ? 'servers.variables' : 'servers.token')} hint={t(kept ? 'servers.secret_kept' : program ? 'servers.variables_hint' : 'servers.token_hint')}>
        {program ? (
          <textarea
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
      {form.allowed.length > 0 && (
        <section className={names.stack}>
          <h3>{t('servers.allowed')}</h3>
          <ul className="usage-list">
            {form.allowed.map((tool) => (
              <li key={tool}>
                <code className="usage-list__text">{tool}</code>
                <IconButton icon={X} label={t('servers.forbid', { tool })} onClick={() => form.forbid(tool)} />
              </li>
            ))}
          </ul>
        </section>
      )}
      {form.error && <Problem error={form.error} />}
      {form.tools && (
        <section className={names.stack} role="status">
          <h3>{t('servers.works', { count: form.tools.length })}</h3>
          <ul className="looked">
            {form.tools.map((tool) => (
              <li key={tool.name}>
                <code>{tool.name}</code>
                <span className={names.muted}>{tool.about.split('\n')[0]}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Window>
  );
}
