import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { commandLine } from './bridge';

/** The newer generation has no handshake: every request says who it is. */
export type Generation = '2025-06-18' | '2026-07-28';

export interface Reply {
  text: string;
  isError: boolean;
  /** The answer's first line, read as JSON. */
  data: Record<string, unknown>;
}

interface Message {
  id?: number;
  method?: string;
  params?: Record<string, unknown>;
  result?: Record<string, unknown>;
  error?: { message: string };
}

/**
 * A hand written MCP client over `apivo mcp`, so every run goes the same way: no model, no network
 * beyond the test server.
 */
export class Agent {
  private readonly child: ChildProcessWithoutNullStreams;
  private readonly waiting = new Map<number, (message: Message) => void>();
  private last = 0;
  /** Questions this client was asked through elicitation. */
  readonly asked: string[] = [];
  /** What the client answers when asked. */
  accept = true;

  constructor(
    folder: string,
    workspace: string,
    private readonly generation: Generation = '2025-06-18',
    private readonly canAsk = false,
  ) {
    this.child = spawn(commandLine, ['mcp'], {
      cwd: workspace,
      env: { ...process.env, APIVO_DATA: join(folder, 'data'), HOME: join(folder, 'nha') },
    });
    createInterface(this.child.stdout).on('line', (line) => this.hear(JSON.parse(line)));
  }

  private hear(message: Message): void {
    if (message.method === 'elicitation/create') {
      this.asked.push(String(message.params?.message));
      this.write({ id: message.id, result: this.consent() });
      return;
    }
    if (message.id !== undefined) this.waiting.get(message.id)?.(message);
  }

  private consent() {
    return this.accept ? { action: 'accept', content: {} } : { action: 'decline' };
  }

  private write(message: Message | Record<string, unknown>): void {
    this.child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
  }

  private meta() {
    return {
      'io.modelcontextprotocol/protocolVersion': this.generation,
      'io.modelcontextprotocol/clientInfo': { name: 'Test agent', version: '1' },
      'io.modelcontextprotocol/clientCapabilities': this.canAsk ? { elicitation: {} } : {},
    };
  }

  private request(method: string, params: Record<string, unknown> = {}): Promise<Message> {
    this.last += 1;
    const id = this.last;
    const answered = new Promise<Message>((done) => this.waiting.set(id, done));
    const isNew = this.generation === '2026-07-28';
    this.write({ id, method, params: isNew ? { ...params, _meta: this.meta() } : params });
    return answered;
  }

  /** Returns the versions or the handshake the server answered with. */
  async open(): Promise<Record<string, unknown>> {
    if (this.generation === '2026-07-28') {
      return (await this.request('server/discover')).result ?? {};
    }
    const { result } = await this.request('initialize', {
      protocolVersion: this.generation,
      capabilities: this.canAsk ? { elicitation: {} } : {},
      clientInfo: { name: 'Test agent', version: '1' },
    });
    this.write({ method: 'notifications/initialized' });
    return result ?? {};
  }

  async tools(): Promise<string[]> {
    const { result } = await this.request('tools/list');
    return ((result?.tools ?? []) as { name: string }[]).map((tool) => tool.name);
  }

  async call(name: string, args: Record<string, unknown> = {}): Promise<Reply> {
    let answer = await this.request('tools/call', { name, arguments: args });
    // The newer generation asks by answering, and the client calls again with what was said.
    while (answer.result?.resultType === 'input_required') {
      const inputs = answer.result.inputRequests as Record<string, { params: { message: string } }>;
      for (const one of Object.values(inputs)) this.asked.push(one.params.message);
      answer = await this.request('tools/call', {
        name,
        arguments: args,
        requestState: answer.result.requestState,
        inputResponses: Object.fromEntries(Object.keys(inputs).map((key) => [key, this.consent()])),
      });
    }
    if (answer.error) return { text: answer.error.message, isError: true, data: {} };
    const content = answer.result?.content as { text: string }[];
    const text = content.map((one) => one.text).join('');
    let data: Record<string, unknown> = {};
    try {
      data = JSON.parse(text.split('\n')[0] ?? '');
    } catch {
      // Plain text, such as a refusal.
    }
    return { text, isError: answer.result?.isError === true, data };
  }

  /** Takes back the last call, as a user pressing Escape in their agent does. */
  cancel(): void {
    this.write({
      method: 'notifications/cancelled',
      params: { requestId: this.last, reason: 'the user stopped it' },
    });
  }

  /** As if the agent's program died. */
  kill(): void {
    this.child.kill('SIGKILL');
  }

  close(): void {
    this.child.stdin.end();
  }
}
