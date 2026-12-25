import addFormats from 'ajv-formats';
import Ajv, { type ValidateFunction } from 'ajv/dist/2020.js';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, type World } from './world';

export const contract = JSON.parse(readFileSync(join(import.meta.dirname, '../../docs/api/openapi.json'), 'utf8'));
const ajv = new Ajv({ strict: false });
addFormats(ajv);
ajv.addSchema(contract, 'api');

export type Method = 'get' | 'post' | 'put' | 'delete';

const pointer = (...parts: string[]) =>
  `api#/${parts.map((part) => encodeURIComponent(part.replaceAll('~', '~0').replaceAll('/', '~1'))).join('/')}`;

function schemaFor(method: Method, path: string, status: number, kind: string): ValidateFunction | undefined {
  const place = String(status) in contract.paths[path][method].responses;
  return place
    ? ajv.getSchema(pointer('paths', path, method, 'responses', String(status), 'content', kind, 'schema'))
    : ajv.getSchema(pointer('components', 'schemas', 'Error'));
}

/** What is wrong with an answer, compared with a schema of the contract. */
export function mistakes(schema: string, answer: unknown) {
  const fits = ajv.getSchema(pointer('components', 'schemas', schema))!;
  return fits(answer) ? [] : fits.errors;
}

/** Calls the service directly and checks every answer against the contract. */
export class Client {
  readonly used = new Set<string>();
  private constructor(
    private readonly base: string,
    private readonly token: string,
  ) {}

  static async signIn(world: World) {
    const link = new URL(await world.start());
    const base = `${link.origin}/api/v1`;
    const code = new URLSearchParams(link.hash.slice(1)).get('code');
    const response = await fetch(`${base}/session`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ code }),
    });
    return new Client(base, (await response.json()).token);
  }

  /** `path` as in the contract; `values` fill its gaps, the rest is the query. */
  async call(
    method: Method,
    path: string,
    values: Record<string, string> = {},
    body?: unknown,
    headers = {},
    /** Each line of a stream, as soon as it is there. */
    onLine?: (line: Record<string, unknown>) => Promise<unknown>,
  ) {
    this.used.add(`${method} ${path}`);
    const query = new URLSearchParams();
    let url = path;
    for (const [name, value] of Object.entries(values)) {
      if (path.includes(`{${name}}`)) url = url.replace(`{${name}}`, encodeURIComponent(value));
      else query.set(name, value);
    }
    const response = await fetch(`${this.base}${url}${query.size ? `?${query}` : ''}`, {
      method,
      headers: { authorization: `Bearer ${this.token}`, 'content-type': 'application/json', ...headers },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const text = onLine ? await follow(response, onLine) : await response.text();
    const kind = response.headers.get('content-type') ?? '';
    if (kind === 'application/octet-stream') {
      expect(contract.paths[path][method].responses[200].content).toHaveProperty([kind]);
      return { status: response.status, data: text, headers: response.headers };
    }
    if (kind.startsWith('image/')) {
      expect(contract.paths[path][method].responses[200].content).toHaveProperty(['image/*']);
      return { status: response.status, data: null, headers: response.headers };
    }
    const parts = kind.includes('ndjson') ? text.trim().split('\n') : text ? [text] : [];
    const validate = text ? schemaFor(method, path, response.status, kind) : undefined;
    if (text) expect(validate, `${method} ${path} ${response.status} ${kind}`).toBeDefined();
    for (const part of parts) {
      const valid = validate!(JSON.parse(part));
      expect(valid, `${method} ${path}: ${ajv.errorsText(validate!.errors)}\n${part.slice(0, 400)}`).toBe(true);
    }
    expect(response.headers.get('x-request-id')).toBeTruthy();
    return {
      status: response.status,
      data: parts.length ? JSON.parse(parts.at(-1)!) : null,
      headers: response.headers,
    };
  }
}

async function follow(response: Response, onLine: (line: Record<string, unknown>) => Promise<unknown>) {
  let text = '';
  let done = 0;
  const decoder = new TextDecoder();
  for await (const chunk of response.body as unknown as AsyncIterable<Uint8Array>) {
    text += decoder.decode(chunk, { stream: true });
    for (let end = text.indexOf('\n', done); end >= 0; end = text.indexOf('\n', done)) {
      await onLine(JSON.parse(text.slice(done, end)));
      done = end + 1;
    }
  }
  return text;
}
