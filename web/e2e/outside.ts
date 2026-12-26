import { writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import { McpDirectory } from './directory';
import { Hub } from './hub';
import { expect, test as base } from './world';

/** Stands in for GitHub, for the registry of skills, and for the directory of MCP servers. */
export class Outside {
  /** Id of a key that was added, once it was. */
  readonly keys: string[] = [];
  keyId = '';
  /** Repositories, issues and so on. */
  readonly hub = new Hub();
  readonly directory = new McpDirectory();
  /** What GitHub knows about repositories, by `owner/name`. */
  standings: Record<string, object> = {};
  /** The latest version of this program. */
  latest: object | undefined;
  private readonly server = createServer((request, response) => {
    let body = '';
    request.on('data', (part) => (body += part));
    request.on('end', () => {
      const call = `${request.method} ${request.url}`;
      const answer = this.answer(call, body);
      const other = this.directory.answer(call);
      const reply = answer ? undefined : (other ?? this.hub.answer(call, body, `http://${request.headers.host}`));
      if (reply) {
        const text = typeof reply.body === 'string' ? reply.body : JSON.stringify(reply.body ?? {});
        response.writeHead(reply.status ?? 200, reply.headers);
        response.end(reply.status === 204 ? undefined : text);
        return;
      }
      response.writeHead(answer ? 200 : 404, {
        'content-type': 'application/json',
        'x-oauth-scopes': 'repo, write:gpg_key',
      });
      response.end(JSON.stringify(answer ?? { message: 'Not Found' }));
    });
  });

  async start() {
    await new Promise<void>((resolve) => this.server.listen(0, '127.0.0.1', resolve));
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}`;
  }

  stop() {
    this.server.closeAllConnections();
    this.server.close();
  }

  private answer(call: string, body: string): unknown {
    if (call === 'GET /repos/OwOTeam/OwO-Git-Agent/releases/latest') return this.latest;
    if (call === 'GET /user') return { login: 'ann' };
    if (call === 'POST /user/gpg_keys') {
      expect(body).toContain('BEGIN PGP PUBLIC KEY BLOCK');
      expect(body).not.toContain('PRIVATE');
      this.keys.push(this.keyId);
      return {};
    }
    if (call.startsWith('GET /user/gpg_keys')) {
      return this.keys.map((id) => ({ key_id: id, emails: [{ email: 'ann@example.com', verified: true }] }));
    }
    if (call === 'POST /graphql' && body.includes('viewerIsAMember')) {
      const { variables } = JSON.parse(body) as { variables: Record<string, string> };
      const found: Record<string, unknown> = { viewer: { login: 'ann' } };
      for (let at = 0; variables[`o${at}`]; at++) {
        const name = variables[`n${at}`]!;
        const known = this.standings[`${variables[`o${at}`]}/${name}`];
        found[`r${at}`] = known ? { name, parent: null, ...known } : null;
      }
      return { data: found, errors: [{ type: 'NOT_FOUND', message: 'Could not resolve to a Repository' }] };
    }
    if (call === 'POST /graphql' && /c\d+: object/.test(body)) {
      const count = [...body.matchAll(/c\d+: object/g)].length;
      const commit = { signature: { isValid: true, state: 'VALID' } };
      return { data: { repository: Object.fromEntries(Array.from({ length: count }, (_, at) => [`c${at}`, commit])) } };
    }
    if (call.startsWith('GET /api/search')) {
      return { skills: [{ id: 'bob/skills/pdf', name: 'pdf', installs: 25_000 }] };
    }
    if (call === 'GET /api/download/bob/skills/pdf') {
      const text = '---\nname: pdf\ndescription: Reads PDF files.\nlicense: MIT\n---\n# Read a PDF\n';
      return { hash: 'h1', files: [{ path: 'SKILL.md', contents: text }, { path: 'scripts/read.py', contents: '' }] };
    }
    if (call.includes('/audit/')) {
      return { audits: [{ provider: 'Scanner One', status: 'fail', summary: 'Risk: high' }] };
    }
    return undefined;
  }
}

export const test = base.extend<{ outside: Outside }>({
  outside: async ({ world }, use) => {
    const outside = new Outside();
    const url = await outside.start();
    world.env.OWO_GIT_AGENT_GITHUB_API = url;
    world.env.OWO_GIT_AGENT_SKILLS_API = url;
    world.env.OWO_GIT_AGENT_MCP_MARKET = url;
    // Shows a code and is done when the file exists.
    const gh = join(world.folder, 'gh');
    const done = join(world.folder, 'signed-in');
    writeFileSync(
      gh,
      `#!/bin/sh\ncase "$1 $2" in\n--version*) echo gh ;;\n'auth token') [ -e '${done}' ] && echo token || exit 1 ;;\n` +
        `'auth login') printf '\\n! One-time code (AB12-CD34) copied to clipboard\\nOpen this URL to continue in your web browser: https://github.com/login/device\\n' >&2\nwhile [ ! -e '${done}' ]; do sleep 0.1; done ;;\n'auth logout') rm '${done}' ;;\nesac\n`,
      { mode: 0o755 },
    );
    world.env.OWO_GIT_AGENT_GH = gh;
    await use(outside);
    outside.stop();
  },
});
