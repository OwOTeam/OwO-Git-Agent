import { useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { Reach, RemoteTool, ToolServer } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const BASE = '/mcp-servers';

/** MCP servers the user has added for questions. */
export function useToolServers() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const list = useResource('mcp-servers', () => api.get<ToolServer[]>(BASE));
  const put = ({ id, has_secret, ...server }: ToolServer) => api.put(`${BASE}/${id}`, { ...server, secret: null });
  return {
    list,
    busy,
    turn: (server: ToolServer, on: boolean) => run('turn', () => put({ ...server, on }).then(list.reload)),
    remove: async (server: ToolServer) => {
      const agreed = await confirm({
        title: t('servers.remove_title', { name: server.name }),
        lines: [t('servers.remove_text')],
        confirm: t('servers.remove'),
        danger: true,
      });
      if (!agreed) return false;
      return run('remove', async () => {
        await api.remove(`${BASE}/${server.id}`);
        await list.reload();
        notify({ tone: 'ok', title: t('servers.removed', { name: server.name }) });
      });
    },
  };
}

export type ToolServersState = ReturnType<typeof useToolServers>;

/** A new server, or one that is changed. */
export function useServerForm(server: ToolServer | null, onSaved: () => Promise<unknown>) {
  const [id, setId] = useState(server?.id ?? null);
  const [name, setName] = useState(server?.name ?? '');
  const [kind, setKind] = useState<Reach['kind']>(server?.reach.kind ?? 'program');
  const [place, setPlace] = useState(server ? (server.reach.kind === 'program' ? server.reach.line : server.reach.url) : '');
  /** Null keeps what is stored. */
  const [secret, setSecret] = useState<string | null>(null);
  const [allowed, setAllowed] = useState(server?.allowed ?? []);
  const [tools, setTools] = useState<RemoteTool[] | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true);
    setError(null);
    setTools(null);
    try {
      const reach: Reach = kind === 'program' ? { kind, line: place } : { kind, url: place.trim() };
      const change = { name, reach, on: server?.on ?? true, allowed, secret };
      const saved = await (id ? api.put<ToolServer>(`${BASE}/${id}`, change) : api.post<ToolServer>(BASE, change));
      setId(saved.id);
      setSecret(null);
      await onSaved();
      // Only a server that answers is of use, so it is tried at once.
      setTools(await api.post<RemoteTool[]>(`${BASE}/${saved.id}/test`));
    } catch (reason) {
      setError(toApiError(reason));
    } finally {
      setBusy(false);
    }
  };
  return {
    name,
    setName,
    kind,
    setKind,
    place,
    setPlace,
    secret,
    setSecret,
    hasSecret: server?.has_secret ?? false,
    allowed,
    forbid: (tool: string) => setAllowed(allowed.filter((item) => item !== tool)),
    tools,
    error,
    busy,
    valid: name.trim() !== '' && place.trim() !== '',
    save,
  };
}
