import { useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { Reach, RemoteTool, ServerChange, ToolServer } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const BASE = '/mcp-servers';
/** While one of them is starting, which can take minutes. */
const LOOK = 3000;

const change = (id: string, what: ServerChange) => api.put<ToolServer>(`${BASE}/${id}`, what);

/** MCP servers the user has added for questions. */
export function useToolServers() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const [waits, setWaits] = useState(false);
  const list = useResource(
    'mcp-servers',
    async () => {
      const servers = await api.get<ToolServer[]>(BASE);
      setWaits(servers.some((server) => server.starting));
      return servers;
    },
    waits ? LOOK : 0,
  );
  /** Those that this page connects right now. The list would only hear of them with its next look. */
  const [begun, setBegun] = useState<string[]>([]);
  return {
    isStarting: (server: ToolServer) => server.starting || begun.includes(server.id),
    /** Goes on when the window that asked for it is closed. */
    connect: async (id: string) => {
      setBegun((old) => [...old, id]);
      try {
        return await api.post<RemoteTool[]>(`${BASE}/${id}/test`);
      } finally {
        // First the list, or else it would say for a moment that nothing has happened.
        await list.reload();
        setBegun((old) => old.filter((_, at) => at !== old.indexOf(id)));
      }
    },
    list,
    busy,
    run,
    turn: (server: ToolServer, on: boolean) => run('turn', () => change(server.id, { on }).then(list.reload)),
    stop: (server: ToolServer) => run('stop', () => api.remove(`${BASE}/${server.id}/test`).then(list.reload)),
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
export function useServerTest({ connect, list }: ToolServersState) {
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
      if (run) setTools(await connect(id));
      else await list.reload();
      return true;
    } catch (reason) {
      setError(toApiError(reason));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { tools, error, busy, test };
}

/** Tools the user wants to be asked about again. */
function useForbidden(allowed: string[]) {
  const [forbidden, setForbidden] = useState<string[]>([]);
  return {
    allowed: allowed.filter((tool) => !forbidden.includes(tool)),
    forbid: (tool: string) => setForbidden([...forbidden, tool]),
    forbidden,
  };
}

/** The engine reports one code for both kinds of address. Ignore replies for an earlier edit. */
export function serverPlaceError(code: string | undefined, attempted: Reach | undefined, kind: Reach['kind'], place: string) {
  if (code !== 'mcp_bad_address' || !attempted || attempted.kind !== kind) return;
  if (attempted.kind === 'program') return attempted.line === place ? 'servers.bad_line' : undefined;
  return attempted.url === place.trim() ? 'servers.bad_url' : undefined;
}

/** A new server, or one that was added by hand and is changed. */
export function useServerForm(server: ToolServer | null, servers: ToolServersState) {
  /** As it is stored, as far as this window knows. */
  const [stored, setStored] = useState(server);
  const [name, setName] = useState(server?.name ?? '');
  const [kind, setKind] = useState<Reach['kind']>(server?.reach.kind ?? 'program');
  const [place, setPlace] = useState(server ? (server.reach.kind === 'program' ? server.reach.line : server.reach.url) : '');
  /** Null keeps what is stored. */
  const [secret, setSecret] = useState<string | null>(null);
  const { allowed, forbid, forbidden } = useForbidden(server?.allowed ?? []);
  const { tools, error, busy, test } = useServerTest(servers);
  const [attempted, setAttempted] = useState<Reach>();
  const save = () =>
    test(async () => {
      const reach: Reach = kind === 'program' ? { kind, line: place } : { kind, url: place.trim() };
      setAttempted(reach);
      const moved = JSON.stringify(reach) !== JSON.stringify(stored?.reach);
      const saved = await (stored
        ? change(stored.id, {
            ...(name !== stored.name && { name }),
            ...(moved && { reach }),
            ...(secret !== null && { secret }),
            forbid: forbidden,
          })
        : api.post<ToolServer>(BASE, { name, reach, on: true, allowed: [], secret }));
      setStored(saved);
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
    hasSecret: stored?.has_secret ?? false,
    secretUnread: stored?.secret_unread ?? false,
    allowed,
    forbid,
    tools,
    error: error?.code === 'mcp_bad_address' ? null : error,
    placeError: serverPlaceError(error?.code, attempted, kind, place),
    busy,
    valid: name.trim() !== '' && place.trim() !== '',
    save,
  };
}

/** A server from the directory. Its command is not changed here. */
export function useMarketServerForm(server: ToolServer, servers: ToolServersState) {
  const [stored, setStored] = useState(server);
  const [name, setName] = useState(server.name);
  /** New values by the names of the fields. */
  const [fields, setFields] = useState<Record<string, string>>({});
  /** Only the projects that were clicked. */
  const [projects, setProjects] = useState<Record<string, boolean>>({});
  const { allowed, forbid, forbidden } = useForbidden(server.allowed);
  const { tools, error, busy, test } = useServerTest(servers);
  const ran = stored.origin?.ran ?? false;
  return {
    name,
    setName,
    fields,
    fill: (field: string, value: string) => setFields({ ...fields, [field]: value }),
    mayUse: (project: string) => projects[project] ?? stored.origin?.projects.includes(project) ?? false,
    let: (project: string, inside: boolean) => setProjects({ ...projects, [project]: inside }),
    allowed,
    forbid,
    tools,
    error,
    busy,
    ran,
    secretUnread: stored.secret_unread,
    valid: name.trim() !== '',
    /** One that has never run is only saved: running it is a step of its own. */
    save: () =>
      test(async () => {
        const fresh = Object.fromEntries(Object.entries(fields).filter(([, value]) => value.trim()));
        const saved = await change(stored.id, {
          ...(name !== stored.name && { name }),
          fields: fresh,
          projects,
          forbid: forbidden,
        });
        setStored(saved);
        setFields({});
        setProjects({});
        return saved.id;
      }, ran),
  };
}
