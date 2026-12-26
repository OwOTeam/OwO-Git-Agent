import { useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { Reach, RemoteTool, ToolServer } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const BASE = '/mcp-servers';

/** What a change consists of. What only the service knows is left out. */
const changeOf = ({ name, reach, on, allowed }: ToolServer) => ({ name, reach, on, allowed, secret: null });

/** MCP servers the user has added for questions. */
export function useToolServers() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const list = useResource('mcp-servers', () => api.get<ToolServer[]>(BASE));
  return {
    list,
    busy,
    run,
    turn: (server: ToolServer, on: boolean) =>
      run('turn', () => api.put(`${BASE}/${server.id}`, { ...changeOf(server), on }).then(list.reload)),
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

/** Connects and lists the tools. Only a server that answers is of use. */
export function useServerTest(onDone: () => Promise<unknown>) {
  const [tools, setTools] = useState<RemoteTool[] | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [busy, setBusy] = useState(false);
  /** `first` saves what was entered and says which server it is. */
  const test = async (first: () => Promise<string>, run = true) => {
    setBusy(true);
    setError(null);
    setTools(null);
    try {
      const id = await first();
      if (run) setTools(await api.post<RemoteTool[]>(`${BASE}/${id}/test`));
      return true;
    } catch (reason) {
      setError(toApiError(reason));
      return false;
    } finally {
      // Even if it did not answer, it is saved now, and may be switched on.
      await onDone();
      setBusy(false);
    }
  };
  return { tools, error, busy, test };
}

/** A new server, or one that was added by hand and is changed. */
export function useServerForm(server: ToolServer | null, onSaved: () => Promise<unknown>) {
  const [id, setId] = useState(server?.id ?? null);
  const [name, setName] = useState(server?.name ?? '');
  const [kind, setKind] = useState<Reach['kind']>(server?.reach.kind ?? 'program');
  const [place, setPlace] = useState(server ? (server.reach.kind === 'program' ? server.reach.line : server.reach.url) : '');
  /** Null keeps what is stored. */
  const [secret, setSecret] = useState<string | null>(null);
  const [allowed, setAllowed] = useState(server?.allowed ?? []);
  const { tools, error, busy, test } = useServerTest(onSaved);
  const save = () =>
    test(async () => {
      const reach: Reach = kind === 'program' ? { kind, line: place } : { kind, url: place.trim() };
      const change = { name, reach, on: server?.on ?? true, allowed, secret };
      const saved = await (id ? api.put<ToolServer>(`${BASE}/${id}`, change) : api.post<ToolServer>(BASE, change));
      setId(saved.id);
      setSecret(null);
      return saved.id;
    });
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

/** A server from the directory. Its command is not changed here. */
export function useMarketServerForm(server: ToolServer, onSaved: () => Promise<unknown>) {
  const [name, setName] = useState(server.name);
  /** New values by the names of the fields. */
  const [fields, setFields] = useState<Record<string, string>>({});
  const [projects, setProjects] = useState(server.origin?.projects ?? []);
  const [allowed, setAllowed] = useState(server.allowed);
  const { tools, error, busy, test } = useServerTest(onSaved);
  const ran = server.origin?.ran ?? false;
  return {
    name,
    setName,
    fields,
    fill: (field: string, value: string) => setFields({ ...fields, [field]: value }),
    projects,
    let: (project: string, inside: boolean) =>
      setProjects(inside ? [...projects, project] : projects.filter((item) => item !== project)),
    allowed,
    forbid: (tool: string) => setAllowed(allowed.filter((item) => item !== tool)),
    tools,
    error,
    busy,
    ran,
    valid: name.trim() !== '',
    /** One that has never run is only saved: running it is a step of its own. */
    save: () =>
      test(async () => {
        const fresh = Object.fromEntries(Object.entries(fields).filter(([, value]) => value.trim()));
        const change = { ...changeOf(server), name, allowed, fields: fresh, projects };
        const saved = await api.put<ToolServer>(`${BASE}/${server.id}`, change);
        setFields({});
        return saved.id;
      }, ran),
  };
}
