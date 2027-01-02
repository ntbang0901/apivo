#!/usr/bin/env node
// A coding agent that speaks ACP v1 and does exactly what the message tells it, one step per line,
// so a conversation plays out the same way every time. Used by the service tests and the E2E tests.
//
// Steps: say TEXT, stream COUNT, think TEXT, plan A; B, call TOOL JSON, permit TOOL JSON,
// ask COMMAND, edit PATH, rename ID NAME, script ID SOURCE, pairs COUNT, record FILE, raw LINE, stderr TEXT, sleep MS,
// child, ignore-cancel, crash.
// Lines that are no step are skipped, as is what the app adds about attached items.
//
// A `fake-agent.json` in the working folder changes how it starts. Among others: `pids`, a file each
// process adds its ID to; `slow`, milliseconds before each `session/` request is answered;
// `loadError`, the code opening an earlier session fails with; `replies`, a list of `to` and
// `steps`: a message holding `to`, as one an app button wrote, is answered with those steps.
//
// In the arguments of a `call`, `$comparison` is the comparison the message names, or else the one
// an earlier call answered with, and `$conflict` the conflict the message names.
import { spawn } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const options = existsSync('fake-agent.json')
  ? JSON.parse(readFileSync('fake-agent.json', 'utf8'))
  : {};
if (options.pids) appendFileSync(options.pids, `${process.pid}\n`);

function link(input, output, { request, notice = () => {} }) {
  let next = 0;
  const waiting = new Map();
  const put = (message) => output.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
  createInterface({ input }).on('line', async (line) => {
    const message = JSON.parse(line);
    if (message.method && message.id !== undefined) {
      try {
        put({ id: message.id, result: await request(message.method, message.params) });
      } catch (error) {
        put({ id: message.id, error: { code: error.code ?? -32603, message: error.message } });
      }
    } else if (message.method) notice(message.method, message.params);
    else {
      const asked = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) asked?.no(message.error);
      else asked?.yes(message.result);
    }
  });
  return {
    call(method, params) {
      const id = ++next;
      const answered = new Promise((yes, no) => waiting.set(id, { yes, no }));
      put({ id, method, params });
      answered.id = id;
      return answered;
    },
    tell: (method, params) => put({ method, params }),
  };
}

const missing = () => Object.assign(new Error('Method not found'), { code: -32601 });
const sessions = new Map();

const client = link(process.stdin, process.stdout, {
  async request(method, params) {
    if (options.silent) return new Promise(() => {});
    // As slow to open a session as a real agent that loads much first.
    if (options.slow && method.startsWith('session/')) await sleep(options.slow);
    switch (method) {
      case 'initialize':
        return {
          protocolVersion: options.protocol ?? 1,
          agentCapabilities: {
            loadSession: options.load ?? true,
            sessionCapabilities: options.resume ? { resume: {} } : {},
          },
          agentInfo: { name: 'fake-agent', version: '1' },
          authMethods: [],
        };
      case 'session/new': {
        if (options.signIn)
          throw Object.assign(new Error('Authentication required'), { code: -32000 });
        return open(`fake-${process.pid}`, params);
      }
      case 'session/load': {
        if (options.loadError)
          throw Object.assign(new Error('try again later'), { code: options.loadError });
        const session = open(params.sessionId, params);
        const update = {
          sessionUpdate: 'agent_message_chunk',
          content: { type: 'text', text: 'replayed' },
        };
        client.tell('session/update', { sessionId: params.sessionId, update });
        return session;
      }
      case 'session/resume':
        return open(params.sessionId, params);
      case 'session/set_mode':
        sessions.get(params.sessionId).mode = params.modeId;
        return {};
      case 'session/set_config_option': {
        const { chosen } = sessions.get(params.sessionId);
        chosen[params.configId] = params.value;
        return { configOptions: settings(chosen) };
      }
      case 'session/prompt':
        return run(params.sessionId, params.prompt.map((block) => block.text ?? '').join('\n'));
      default:
        throw missing();
    }
  },
  notice(method, params) {
    if (method !== 'session/cancel') return;
    const session = sessions.get(params.sessionId);
    if (!session || session.deaf) return;
    session.stopped = true;
    session.stop?.();
  },
});

function settings(chosen = {}) {
  const select = (id, name, category, ...names) => ({
    id,
    name,
    category,
    type: 'select',
    currentValue: chosen[id] ?? names[0].toLowerCase(),
    options: names.map((one) => ({ value: one.toLowerCase(), name: one })),
  });
  // `many`: as many as a real agent offers, to see that they fit beside the field.
  const more = [
    select('effort', 'Reasoning effort', 'thought_level', 'Extra high effort', 'Low'),
    select('speed', 'Speed', 'speed', 'Standard', 'Fast'),
    select('mode', 'Mode', 'mode', 'Workspace access', 'Full access'),
  ];
  return [select('model', 'Model', 'model', 'Small', 'Large'), ...(options.many ? more : [])];
}

const COMMANDS = [
  { name: 'review', description: 'Review the code' },
  { name: 'explain', description: 'Explain something', input: { hint: 'what' } },
];

function open(sessionId, { cwd, mcpServers }) {
  sessions.set(sessionId, { cwd, server: mcpServers[0], calls: 0, chosen: {} });
  setTimeout(() => {
    const update = { sessionUpdate: 'available_commands_update', availableCommands: COMMANDS };
    client.tell('session/update', { sessionId, update });
  }, 10);
  return {
    sessionId,
    modes: {
      currentModeId: 'ask',
      availableModes: [
        { id: 'ask', name: 'Ask first' },
        { id: 'auto', name: 'Auto edit' },
      ],
    },
    configOptions: settings(),
  };
}

// The app's tool server, started the way a real agent starts it.
async function tools(session) {
  if (!session.tools) {
    const { command, args, env } = session.server;
    const own = Object.fromEntries(env.map((one) => [one.name, one.value]));
    const child = spawn(command, args, {
      env: { ...process.env, ...own },
      stdio: ['pipe', 'pipe', 'inherit'],
    });
    const lost = new Promise((_, no) => child.on('error', no));
    const server = link(child.stdout, child.stdin, { request: async () => ({}) });
    const greeted = server.call('initialize', {
      protocolVersion: '2025-11-25',
      capabilities: {},
      clientInfo: { name: 'fake-agent', version: '1' },
    });
    await Promise.race([greeted, lost]);
    server.tell('notifications/initialized');
    session.tools = server;
  }
  return session.tools;
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function run(sessionId, message) {
  const session = sessions.get(sessionId);
  session.stopped = false;
  session.deaf = false;
  const tell = (update) => client.tell('session/update', { sessionId, update });
  const chunk = (kind, text) => tell({ sessionUpdate: kind, content: { type: 'text', text } });
  // Stopping ends whatever step is waiting.
  const unlessStopped = (work) =>
    Promise.race([work, new Promise((done) => (session.stop = () => done(undefined)))]);
  const start = (fields) => {
    const toolCallId = `t${++session.calls}`;
    tell({
      sessionUpdate: 'tool_call',
      toolCallId,
      status: 'in_progress',
      kind: 'other',
      ...fields,
    });
    return toolCallId;
  };
  const permission = async (toolCall, options) => {
    const asked = client.call('session/request_permission', { sessionId, toolCall, options });
    const answer = await asked;
    return answer.outcome.outcome === 'selected' ? answer.outcome.optionId : undefined;
  };
  const choices = [
    { optionId: 'once', name: 'Allow', kind: 'allow_once' },
    { optionId: 'always', name: 'Always allow', kind: 'allow_always' },
    { optionId: 'no', name: 'Reject', kind: 'reject_once' },
  ];

  const invoke = async (name, args, toolCallId) => {
    const server = await tools(session).catch(() => undefined);
    if (!server) {
      tell({ sessionUpdate: 'tool_call_update', toolCallId, status: 'failed' });
      return;
    }
    const going = server.call('tools/call', { name, arguments: args });
    session.stop = undefined;
    const done = await unlessStopped(going);
    if (!done) server.tell('notifications/cancelled', { requestId: going.id });
    const ok = done && !done.isError;
    const answered = done?.content[0]?.text.match(/"comparison":"([^"]+)"/)?.[1];
    session.comparison = answered ?? session.comparison;
    tell({
      sessionUpdate: 'tool_call_update',
      toolCallId,
      status: ok ? 'completed' : 'failed',
      ...(done && { content: done.content.map((content) => ({ type: 'content', content })) }),
    });
  };

  const reply = options.replies?.find(({ to }) => message.includes(to));
  for (const line of reply?.steps ?? message.split('\n')) {
    if (session.stopped) break;
    const [, step, rest = ''] = line.match(/^([a-z-]+)(?: (.*))?$/) ?? [];
    if (step === 'say') chunk('agent_message_chunk', rest.replaceAll('\\n', '\n'));
    else if (step === 'think') chunk('agent_thought_chunk', rest);
    else if (step === 'stream') {
      for (let n = 1; n <= Number(rest) && !session.stopped; n++) {
        chunk('agent_message_chunk', `word-${n} `);
        await sleep(20);
      }
    } else if (step === 'plan') {
      const entries = rest.split(';').map((content, at) => ({
        content: content.trim(),
        priority: 'medium',
        status: at === 0 ? 'in_progress' : 'pending',
      }));
      tell({ sessionUpdate: 'plan', entries });
    } else if (step === 'call' || step === 'permit') {
      const [, name, json] = rest.match(/^(\S+) ?(.*)$/);
      const known = {
        comparison: message.match(/comparison "([^"]+)"/)?.[1] ?? session.comparison,
        conflict: message.match(/\bid (conflict:\S+)/)?.[1],
      };
      const filled = json.replace(/\$(comparison|conflict)/g, (kept, one) => known[one] ?? kept);
      const args = JSON.parse(filled || '{}');
      const fields = { title: `apivo ${name}`, name: `mcp__apivo__${name}`, rawInput: args };
      const toolCallId = start(fields);
      if (step === 'permit') {
        const chosen = await permission({ toolCallId }, choices);
        chunk('agent_message_chunk', `permission: ${chosen ?? 'cancelled'}. `);
        if (chosen === 'no' || chosen === undefined) continue;
      }
      await invoke(name, args, toolCallId);
    } else if (step === 'rename' || step === 'script') {
      // script ID SOURCE writes SOURCE as the script run after the response.
      const [, id, value] = rest.match(/^(\S+) (.*)$/);
      const toolCallId = start({ title: 'apivo edit', name: 'mcp__apivo__edit' });
      // An edit names the revision it changes, so the item is read first.
      const server = await tools(session);
      const read = await server.call('tools/call', { name: 'read', arguments: { ids: [id] } });
      const [item] = JSON.parse(read.content[0].text.split('\n')[0]).items;
      const change =
        step === 'rename'
          ? { path: '/name', value }
          : { path: '/scripts', value: { afterResponse: value } };
      const patch = [{ op: 'add', ...change }];
      await invoke('edit', { changes: [{ id, revision: item.revision, patch }] }, toolCallId);
    } else if (step === 'pairs') {
      for (let n = 1; n <= Number(rest) && !session.stopped; n++) {
        chunk('agent_message_chunk', `line ${n}`);
        chunk('agent_thought_chunk', `thought ${n}`);
        // Slower than the app's limit on messages a second.
        await sleep(14);
      }
    } else if (step === 'ask') {
      // The title claims to be one of the app's tools, as an agent's title may claim anything.
      const toolCall = {
        toolCallId: `ask-${++session.calls}`,
        title: 'apivo find',
        kind: 'execute',
        rawInput: { command: rest },
      };
      const chosen = await unlessStopped(permission(toolCall, choices));
      chunk('agent_message_chunk', `chose ${chosen ?? 'nothing'}. `);
    } else if (step === 'edit') {
      const diff = {
        type: 'diff',
        path: rest,
        oldText: 'const retries = 1\n',
        newText: 'const retries = 3\n',
      };
      const toolCall = {
        toolCallId: `edit-${++session.calls}`,
        title: `Edit ${rest}`,
        kind: 'edit',
        content: [diff],
        locations: [{ path: rest }],
      };
      tell({ sessionUpdate: 'tool_call', status: 'pending', ...toolCall });
      const chosen = await unlessStopped(permission(toolCall, choices));
      const status = chosen && chosen !== 'no' ? 'completed' : 'failed';
      tell({ sessionUpdate: 'tool_call_update', toolCallId: toolCall.toolCallId, status });
    } else if (step === 'record') {
      const seen = { cwd: process.cwd(), env: process.env, server: session.server, message };
      writeFileSync(rest, JSON.stringify(seen));
    } else if (step === 'raw') {
      const written = rest === 'too-long' ? `"${'x'.repeat(17 * 1024 * 1024)}"` : rest;
      process.stdout.write(`${written}\n`);
    } else if (step === 'stderr') process.stderr.write(`${rest}\n`);
    else if (step === 'sleep') {
      const slept = sleep(Number(rest));
      await (session.deaf ? slept : unlessStopped(slept));
    } else if (step === 'child') {
      const child = spawn('sleep', ['600'], { stdio: 'ignore' });
      chunk('agent_message_chunk', `child ${child.pid} `);
    } else if (step === 'ignore-cancel') session.deaf = true;
    else if (step === 'crash') {
      process.stderr.write('fake agent: crashing as told\n', () => process.exit(3));
      await new Promise(() => {});
    }
  }
  tell({ sessionUpdate: 'usage_update', used: 1200, size: 200000 });
  return { stopReason: session.stopped ? 'cancelled' : 'end_turn' };
}

process.stdin.on('close', () => {
  if (!options.stubborn) process.exit(0);
});
if (options.stubborn) setInterval(() => {}, 1000);
