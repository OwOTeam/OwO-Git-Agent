import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';

/** Pretends to be an OpenAI-compatible model on this computer. */
export class Model {
  reply = 'ok';
  /** Tools it uses first, one round after the other. Then it replies. */
  rounds: { name: string; input: object }[][] = [];
  /** What is left on the account, as DeepSeek reports it. */
  balance = '50.00';
  /** The same account in dollars. `null` for one that has only yuan. */
  dollars: string | null = null;
  readonly requests: string[] = [];
  /** Answers that nobody waited for until their end. */
  left = 0;
  private held: Promise<void> | null = null;
  /** Models it offers. */
  names = ['small', 'large'];
  /** Counts reported by the model, and the space Ollama has for loaded models. */
  usage = { prompt_tokens: 1200, completion_tokens: 10, prompt_tokens_details: { cached_tokens: 200 } };
  contexts: Record<string, number> = {};
  contextReads = 0;
  private constructor(private readonly server: Server) {}

  /** Stops after the first words of every answer, until what this returns is called. */
  hold(): () => void {
    let go = () => {};
    this.held = new Promise((resolve) => (go = resolve));
    return () => {
      this.held = null;
      go();
    };
  }

  static async start() {
    const server = createServer();
    const model = new Model(server);
    server.on('request', (request, response) => {
      let body = '';
      request.on('data', (part) => (body += part));
      request.on('end', () => {
        if (request.url?.endsWith('/models')) {
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ data: model.names.map((id) => ({ id })) }));
          return;
        }
        if (request.url === '/api/tags') {
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ models: model.names.map((name) => ({ name })) }));
          return;
        }
        if (request.url === '/api/ps') {
          model.contextReads++;
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({
            models: Object.entries(model.contexts).map(([name, context_length]) => ({ name, model: name, context_length })),
          }));
          return;
        }
        if (request.url === '/api/show') {
          response.setHeader('content-type', 'application/json');
          response.end('{}');
          return;
        }
        if (request.method === 'GET' && request.url !== '/user/balance') {
          response.writeHead(404).end();
          return;
        }
        if (request.url === '/user/balance') {
          const info = (currency: string, amount: string) => ({ currency, total_balance: amount, granted_balance: '0.00', topped_up_balance: amount });
          const infos = [info('CNY', model.balance), ...(model.dollars === null ? [] : [info('USD', model.dollars)])];
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ is_available: Number(model.balance) > 0, balance_infos: infos }));
          return;
        }
        model.requests.push(body);
        response.setHeader('content-type', 'text/event-stream');
        const calls = body.includes('"tools"') ? model.rounds.shift() : undefined;
        if (calls) {
          const tool_calls = calls.map(({ name, input }, index) => ({
            index, id: `call-${index}`, type: 'function', function: { name, arguments: JSON.stringify(input) },
          }));
          response.write(`data: ${JSON.stringify({ choices: [{ delta: { tool_calls } }] })}\n\n`);
          response.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: 'tool_calls' }] })}\n\n`);
          return;
        }
        const [first, ...others] = model.reply.match(/[\s\S]{1,12}/g) ?? [];
        const say = (content?: string) => content && response.write(`data: ${JSON.stringify({ choices: [{ delta: { content } }] })}\n\n`);
        response.on('close', () => (model.left += response.writableFinished ? 0 : 1));
        say(first);
        const last = { choices: [{ delta: {}, finish_reason: 'stop' }], usage: model.usage };
        const finish = () => {
          others.forEach(say);
          response.end(`data: ${JSON.stringify(last)}\n\ndata: [DONE]\n\n`);
        };
        if (model.held) void model.held.then(finish);
        else finish();
      });
    });
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    return model;
  }

  get url() {
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}/v1`;
  }

  stop() {
    this.server.closeAllConnections();
    this.server.close();
  }
}
