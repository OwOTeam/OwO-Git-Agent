import { existsSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { World } from './world';

type Entry = { server: Record<string, unknown> & { name: string }; _meta?: object };

const OFFICIAL = 'io.modelcontextprotocol.registry/official';
const BY_PUBLISHER = 'io.modelcontextprotocol.registry/publisher-provided';

export const DEMO = 'io.github.example/demo-sql';

function entry(name: string, title: string, about: string, more: object, github?: object): Entry {
  return {
    server: {
      name,
      title,
      description: about,
      version: '2.4.1',
      repository: { url: `https://github.com/${name.replace('io.github.', '')}`, source: 'github' },
      ...(github && { _meta: { [BY_PUBLISHER]: { github } } }),
      ...more,
    },
    _meta: { [OFFICIAL]: { status: 'active', publishedAt: '2026-12-20T08:00:00Z', updatedAt: '2026-12-20T08:00:00Z' } },
  };
}

/** A program for databases. It needs a key. */
export function demo(version = '2.4.1', variables: object[] = [{ name: 'ZONE', description: 'Where the database is.', default: 'eu' }]) {
  const key = { name: 'SECRET_WORD', description: 'The password of the database.', isRequired: true, isSecret: true };
  return entry(
    DEMO,
    'Demo SQL',
    'Runs queries in a database and explains its tables.',
    {
      version,
      packages: [
        {
          registryType: 'npm',
          identifier: '@example/demo-sql',
          version,
          transport: { type: 'stdio' },
          packageArguments: [{ type: 'positional', value: '--read-only' }],
          environmentVariables: [key, ...variables],
        },
      ],
    },
    { license: 'MIT License', stargazerCount: 1240, pushedAt: '2026-12-22T08:00:00Z' },
  );
}

const online = (url: string, headers: object[] = []) => ({ remotes: [{ type: 'streamable-http', url, headers }] });

/** All of them have the word “database”: a key, a sign-in, both ways, and what cannot be added. */
const ENTRIES: Entry[] = [
  demo(),
  entry('com.example/charts', 'Charts', 'Draws charts from a database.', online('https://mcp.example.com/mcp')),
  entry(
    'io.github.example/a-server-with-a-very-long-name-that-nobody-shortened',
    'A Server With a Very Long Name That Nobody Has Shortened for Small Screens',
    'Copies one database into another one, compares both of them table by table, and writes down what is different.',
    {
      packages: [
        {
          registryType: 'pypi',
          identifier: 'example-database-copier-with-a-long-name',
          version: '2.4.1',
          transport: { type: 'stdio' },
          packageArguments: [{ type: 'named', name: '--compare-every-table-of-the-database', value: 'yes' }],
          environmentVariables: Array.from({ length: 5 }, (_, at) => ({ name: `OPTION_NUMBER_${at + 1}`, description: 'May stay empty.' })),
        },
      ],
      ...online('https://copier.example.com/mcp', [{ name: 'X-API-Key', isRequired: true, isSecret: true }]),
    },
  ),
  entry('io.github.example/dotnet', 'Dotnet Database', 'Talks to a database.', {
    packages: [{ registryType: 'nuget', identifier: 'Example.Database', version: '2.4.1', transport: { type: 'stdio' } }],
  }),
  // Without a name it cannot be read.
  { server: { title: 'Nameless database' } } as unknown as Entry,
];

/** Stands in for the directory of MCP servers. No test asks the real one. */
export class McpDirectory {
  entries = ENTRIES;
  /** What it was asked, without the address. */
  readonly asked: string[] = [];
  /** Answers with an error of its own. */
  broken = false;

  answer(call: string): { status?: number; headers?: Record<string, string>; body: unknown } | undefined {
    const path = call.startsWith('GET /v0.1/servers') && call.slice('GET /v0.1/servers'.length);
    if (path === false) return undefined;
    this.asked.push(path);
    const headers = { 'content-type': 'application/json' };
    if (this.broken) return { status: 503, headers, body: {} };
    if (path.startsWith('?')) {
      const words = new URLSearchParams(path).get('search')!.toLowerCase();
      return { headers, body: { servers: this.entries.filter((entry) => JSON.stringify(entry).toLowerCase().includes(words)) } };
    }
    const name = decodeURIComponent(path.split('/')[1]!);
    const found = this.entries.find((entry) => entry.server.name === name);
    return found ? { headers, body: found } : { status: 404, headers, body: { error: 'Server not found' } };
  }
}

/** Stands in for the programs that would download a server. They note how they were called. */
export function runners(world: World) {
  const program = join(import.meta.dirname, '../../crates/engine/tests/agents/runner');
  for (const name of ['npx', 'uvx']) symlinkSync(program, join(world.folder, 'bin', name));
  const file = join(world.folder, 'bin/calls');
  return {
    /** From now on, they download for ever. */
    hold: () => writeFileSync(join(world.folder, 'bin/hold'), ''),
    calls: (): { words: string[]; names: string[] }[] =>
      existsSync(file)
        ? readFileSync(file, 'utf8')
            .trim()
            .split('\n')
            .map((line) => JSON.parse(line))
        : [],
  };
}
