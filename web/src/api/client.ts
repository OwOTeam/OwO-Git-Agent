import { desktop } from '../lib/desktop';
import { hasUnsavedText } from '../lib/unsaved';
import type { AssistEvent, ErrorBody } from './types';

/** An error from the service. The interface translates `code`. */
export class ApiError extends Error {
  constructor(
    /** Name without the number, such as `git_dirty`. */
    readonly code: string,
    /** Original text of Git or a provider. */
    readonly detail = '',
    /** Finds the request in the log files. */
    readonly traceId = '',
  ) {
    super(detail || code);
  }
}

export function toApiError(error: unknown): ApiError {
  return error instanceof ApiError ? error : new ApiError('unexpected', String(error));
}

function fromBody(body: Partial<ErrorBody>, status: string): ApiError {
  const code = body.code?.replace(/^\d+_/, '') ?? 'unexpected';
  const detail = body.details?.map((item) => item.text).join('\n') ?? status;
  return new ApiError(code, detail, body.trace_id);
}

const TOKEN_KEY = 'owo-token';

/**
 * Signs in with the one-time code of the link and removes it from the address.
 * Returns the project the link points at. The token stays in this origin's
 * storage: unlike a cookie, other local services never receive it.
 */
export async function signInFromAddress(): Promise<string | null> {
  const values = new URLSearchParams(location.hash.slice(1));
  const code = values.get('code');
  if (!code) return null;
  history.replaceState(null, '', location.pathname);
  const { token } = await request<{ token: string }>('POST', '/session', { code });
  localStorage.setItem(TOKEN_KEY, token);
  return values.get('project');
}

export type Headers = Record<string, string>;

async function send(method: string, path: string, body?: unknown, signal?: AbortSignal, more?: Headers, retry = true) {
  const headers: Headers = { ...more };
  const token = localStorage.getItem(TOKEN_KEY);
  if (token) headers.authorization = `Bearer ${token}`;
  if (body !== undefined) headers['content-type'] = 'application/json';
  // Nothing is updated by itself while somebody looks at the page or has typed something.
  if (document.visibilityState === 'visible' || hasUnsavedText()) headers['x-owo-visible'] = 'yes';
  // Installing another version by hand closes the window, but not a browser.
  if (desktop) headers['x-owo-unsaved'] = hasUnsavedText() ? 'yes' : 'no';
  if (method === 'POST') headers['idempotency-key'] = crypto.randomUUID();
  const options = { method, headers, body: body === undefined ? undefined : JSON.stringify(body), signal };
  let response: Response;
  try {
    response = await fetch(`/api/v1${path}`, options).catch((error) => {
      if (!retry || signal?.aborted || (method !== 'POST' && method !== 'GET')) throw error;
      // The connection broke, so nobody knows whether the change happened. The
      // key makes sure that asking again cannot carry it out twice. Reading can
      // always be repeated.
      return fetch(`/api/v1${path}`, options);
    });
  } catch (error) {
    if (signal?.aborted) throw new ApiError('cancelled');
    throw new ApiError('service_unreachable', String(error));
  }
  if (!response.ok) throw fromBody(await response.json().catch(() => ({})), response.statusText);
  return response;
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
  headers?: Headers,
  signal?: AbortSignal,
  retry = true,
): Promise<T> {
  const response = await send(method, path, body, signal, headers, retry);
  return response.status === 204 ? (undefined as T) : ((await response.json()) as T);
}

type Query = Record<string, string | number | boolean | null | undefined>;

export const api = {
  get: <T>(path: string, query?: Query, headers?: Headers, signal?: AbortSignal) =>
    request<T>('GET', withQuery(path, query), undefined, headers, signal),
  post: <T = void>(path: string, body: unknown = {}, headers?: Headers, signal?: AbortSignal) =>
    request<T>('POST', path, body, headers, signal),
  /** Publishing has its own recovery when delivery cannot be confirmed. */
  postOnce: <T>(path: string, body: unknown) => request<T>('POST', path, body, undefined, undefined, false),
  put: <T>(path: string, body: unknown, headers?: Headers) => request<T>('PUT', path, body, headers),
  remove: <T = void>(path: string, headers?: Headers) => request<T>('DELETE', path, undefined, headers),
  bytes: async (path: string, query?: Query, headers?: Headers) =>
    (await send('GET', withQuery(path, query), undefined, undefined, headers)).arrayBuffer(),
  /** With the type that the service found out. */
  blob: async (path: string, query: Query, signal: AbortSignal) =>
    (await send('GET', withQuery(path, query), undefined, signal)).blob(),
  /** Sends a file as it is. The browser reads it piece by piece. */
  upload: async (path: string, file: Blob, query?: Query) => {
    const token = localStorage.getItem(TOKEN_KEY);
    const response = await fetch(`/api/v1${withQuery(path, query)}`, {
      method: 'PUT',
      headers: { authorization: `Bearer ${token}`, 'content-type': 'application/octet-stream' },
      body: file,
    }).catch((error) => {
      throw new ApiError('service_unreachable', String(error));
    });
    if (!response.ok) throw fromBody(await response.json().catch(() => ({})), response.statusText);
  },
  /** Bytes as they arrive, until the answer ends or `signal` stops it. */
  listen: async (path: string, onBytes: (bytes: Uint8Array) => void, signal: AbortSignal, query?: Query) => {
    const reader = (await send('GET', withQuery(path, query), undefined, signal)).body!.getReader();
    for (;;) {
      const { done, value } = await reader.read().catch((error) => {
        if (signal.aborted) return { done: true, value: undefined };
        throw error;
      });
      if (done) return;
      onBytes(value!);
    }
  },
  /** As a `data:` address: an `<img>` cannot send the token itself. */
  picture: async (path: string, query?: Query) => {
    const blob = await (await send('GET', withQuery(path, query))).blob();
    return new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(blob);
    });
  },
};

function withQuery(path: string, query: Query = {}): string {
  const values = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    if (value !== undefined && value !== null && value !== '') values.set(name, String(value));
  }
  return values.size ? `${path}?${values}` : path;
}

/** Follows a streamed answer. `onText` receives everything written so far. */
export async function follow<T>(
  path: string,
  body: unknown,
  onText: (text: string) => void,
  signal?: AbortSignal,
  onEvent: (event: AssistEvent) => void = () => {},
): Promise<T> {
  const response = await send('POST', path, body, signal);
  const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
  let waiting = '';
  let text = '';
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      waiting += value;
      const lines = waiting.split('\n');
      waiting = lines.pop() ?? '';
      for (const line of lines) {
        const event = JSON.parse(line);
        if (event.type === 'text') onText((text += event.text));
        else if (event.type === 'done') return event.result as T;
        else if (event.type === 'error') throw fromBody(event.error, '');
        else onEvent(event as AssistEvent);
      }
    }
  } catch (error) {
    if (signal?.aborted) throw new ApiError('cancelled');
    throw error;
  }
  throw new ApiError('ai_interrupted');
}
