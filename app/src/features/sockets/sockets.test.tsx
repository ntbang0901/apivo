import { act, render, renderHook, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeAll, beforeEach, expect, it } from 'vitest';
import { ItemContext } from '@/editor/place';
import type { Doc, SendReport, SocketView, WebSocketDoc, WorkspaceInfo } from '@/engine/api';
import { enterWorkspace } from '@/engine/client';
import { contributions, editorFor, register, runCommand } from '@/shell/registry';
import { blankCollection, blankSettings } from '@/state/blank';
import { docOf, editDoc, newRequest, useDocs } from '@/state/docs';
import { sayGoodbye } from '@/state/farewell';
import { reveal } from '@/state/reveal';
import { showSection, useSection } from '@/state/sections';
import { useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { FEATURES } from '..';
import { blankSocket } from './doc';
import { fixesFor } from './fixes';
import { SocketEditor } from './SocketEditor';
import { restore } from './sessions';
import { useSockets } from './store';

register(...FEATURES);

const socket = (change: Partial<WebSocketDoc> = {}): Doc => ({
  ...blankSocket(),
  url: 'wss://a.test/chat',
  ...change,
});

const view = (session: string, change: Partial<SocketView> = {}): SocketView => ({
  session,
  doc: socket() as SocketView['doc'],
  state: 'open',
  protocol: null,
  since: Date.now(),
  url: 'wss://a.test/chat',
  report: null,
  retry: null,
  closed: null,
  heartbeat: { pings: 0, last: null },
  step: 1,
  ...change,
});

const changed = (session: string, change: Partial<SocketView>) => ({
  type: 'socketChanged' as const,
  session,
  state: 'open' as const,
  retry: null,
  closed: null,
  heartbeat: { pings: 0, last: null },
  step: 2,
  ...change,
});

/** A fake engine: sessions open in the state the test chooses. */
function engine(change: Partial<SocketView> = {}, more: Parameters<typeof fakeEngine>[0] = {}) {
  let session = '';
  const fake: FakeEngine = fakeEngine({
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'item.lineage': () => [],
    'live.page': () => ({ rows: [], total: 0, base: 0, dropped: 0, oldest: null }),
    'socket.connect': (params) => {
      session = params.session;
      return view(session, { doc: params.doc as SocketView['doc'], ...change });
    },
    'socket.send': () => ({ seq: 1, missing: [], barred: null }),
    'socket.sessions': () => (session ? [view(session, change)] : []),
    ...more,
  });
  return { ...fake, session: () => session };
}

function open(doc: Doc = socket()) {
  fillWorld([{ id: 'chat', doc, open: true }]);
  render(
    <ItemContext value="chat">
      <SocketEditor id="chat" />
      <ToastHost />
    </ItemContext>,
  );
}

const current = () => docOf('chat')?.doc as Doc & WebSocketDoc;
const click = (name: string) => userEvent.click(screen.getByRole('button', { name }));

beforeAll(() => {
  enterWorkspace('w');
  useSession.setState({ workspace: { id: 'w' } as WorkspaceInfo });
});

beforeEach(() => {
  document.documentElement.lang = 'en';
  sessionStorage.clear();
  useSockets.setState({ workspace: 'w', tabs: {} });
  showSection('websocket', 'chat', 'message');
});

it('pressing Connect opens a session from what is being edited, then Disconnect closes it', async () => {
  const fake = engine({ protocol: 'chat.v2' });
  open();
  await click('Connect');
  expect(await screen.findByText('Connected')).toBeInTheDocument();
  expect(screen.getByText('Subprotocol: chat.v2')).toBeInTheDocument();
  expect(fake.paramsOf('socket.connect')).toMatchObject([
    { doc: { kind: 'websocket', url: 'wss://a.test/chat' } },
  ]);
  await click('Disconnect');
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session: fake.session() }]);
});

it('section names on the left, connection status on the same first row', async () => {
  engine();
  open();
  await click('Connect');
  const state = await screen.findByText('Connected');
  const row = state.closest('[data-response-row="head"]') as HTMLElement;
  expect(row).not.toBeNull();
  const tabs = within(row).getAllByRole('tab');
  expect(tabs.map((tab) => tab.textContent)).toEqual(['Messages', 'Handshake']);
});

it('says which external store it is waiting for while connecting', async () => {
  const fake = engine({ state: 'connecting', since: null });
  open();
  await click('Connect');
  expect(await screen.findByText('Connecting…')).toBeInTheDocument();
  const reading = { type: 'readingStore', send: fake.session(), store: 'Vault công ty' } as const;
  act(() => fake.emit({ ...reading, done: false }));
  expect(screen.getByText('Reading a value from “Vault công ty”…')).toBeInTheDocument();
  act(() => fake.emit({ ...reading, done: true }));
  expect(screen.getByText('Connecting…')).toBeInTheDocument();
});

it('pressing send before connecting connects first, then sends the message being written', async () => {
  const fake = engine();
  open(socket({ message: { type: 'json', text: '{"chào": 1}' } }));
  await click('Connect and send');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(1));
  expect(fake.paramsOf('socket.send')[0]).toMatchObject({
    session: fake.session(),
    message: { type: 'json', text: '{"chào": 1}' },
  });
  expect(screen.getByRole('button', { name: 'Send' })).toBeInTheDocument();
});

it("a refused server opens the Handshake part with the server's words", async () => {
  const report = {
    state: 'failed',
    response: { status: 403, reason: 'Forbidden' },
    hops: [],
    error: {
      kind: 'protocol',
      message: 'server trả 403 thay vì mở WebSocket',
      code: null,
      hint: null,
      barred: null,
    },
    shadowed: [],
    warnings: [],
    missingVariables: [],
    barred: [],
    stale: [],
    elapsed: 12,
  } as unknown as SocketView['report'];
  engine({ state: 'closed', report, since: null });
  open();
  await click('Connect');
  const tab = await screen.findByRole('tab', { name: 'Handshake' });
  await waitFor(() => expect(tab).toHaveAttribute('aria-selected', 'true'));
  expect(screen.getByText(/Server trả 403 thay vì mở WebSocket/)).toBeInTheDocument();
  // The fix button has to open the right section of the editor.
  await click('Open Authorization');
  expect(screen.getByRole('tab', { name: 'Authorization' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
});

it('waiting to reconnect says how long, and offers connecting now or stopping', async () => {
  const fake = engine();
  open();
  await click('Connect');
  await screen.findByText('Connected');
  const session = fake.session();
  act(() => {
    const retry = { attempt: 2, of: 5, at: Date.now() + 3000 };
    fake.emit(changed(session, { state: 'waiting', retry }));
  });
  expect(screen.getByText('Reconnecting in 3 s, attempt 2 of 5')).toBeInTheDocument();
  await click('Connect now');
  expect(fake.paramsOf('socket.retry')).toEqual([{ session }]);
  const waiting = screen.getByRole('button', { name: 'Connect now' }).parentElement as HTMLElement;
  await userEvent.click(within(waiting).getByRole('button', { name: 'Stop' }));
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session }]);
});

it('editing headers while connected says reconnecting is needed to apply', async () => {
  engine();
  open();
  await click('Connect');
  await screen.findByText('Connected');
  const note = /Reconnect to apply what you just changed/;
  expect(screen.queryByText(note)).not.toBeInTheDocument();
  act(() => editDoc<'websocket'>('chat', { message: { type: 'text', text: 'khác' } }));
  expect(screen.queryByText(note)).not.toBeInTheDocument();
  act(() =>
    editDoc<'websocket'>('chat', {
      headers: [{ name: 'X-A', value: '1', description: '', enabled: true }],
    }),
  );
  expect(screen.getByText(note)).toBeInTheDocument();
});

it('save the message being written, load it, delete and undo', async () => {
  engine();
  open(socket({ message: { type: 'text', text: 'xin chào\ndòng hai' } }));
  await click('Save message');
  await userEvent.keyboard('{Enter}');
  expect(current().messages).toMatchObject([{ name: 'xin chào', text: 'xin chào\ndòng hai' }]);
  act(() => editDoc<'websocket'>('chat', { message: { type: 'text', text: '' } }));
  const saved = screen.getByRole('button', { name: /^xin chào/ });
  await userEvent.click(saved);
  expect(current().message.text).toBe('xin chào\ndòng hai');
  saved.focus();
  await userEvent.keyboard('{Delete}');
  expect(current().messages).toEqual([]);
  await click('Undo');
  expect(current().messages).toHaveLength(1);
});

it('when the vault holds a message it says which host, and after allowing it sends that very message', async () => {
  let isAllowed = false;
  const fake = engine(
    {},
    {
      'socket.send': () =>
        isAllowed
          ? { seq: 1, missing: [], barred: null }
          : { seq: null, missing: [], barred: { name: 'khóa', host: 'a.test', redirected: false } },
      'vault.allow': () => {
        isAllowed = true;
        return null;
      },
    },
  );
  open(socket({ message: { type: 'text', text: '{{vault:khóa}}' } }));
  await click('Connect and send');
  expect(
    await screen.findByText(/The vault value khóa is not allowed to reach a\.test/),
  ).toBeVisible();
  await click('Allow this host and send');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(2));
  expect(screen.queryByText(/is not allowed to reach/)).not.toBeInTheDocument();
});

const tabs = (...ids: string[]) => {
  const list = ids.map((id) => ({
    type: 'tab' as const,
    id,
    data: { type: 'item' as const, id },
  }));
  const { model } = useTabs.getState();
  useTabs.setState({
    model: { ...model, root: { type: 'tabset', id: 'main', tabs: list } } as typeof model,
  });
};

it('a server closing right after connecting: the event arriving before the answer is still trusted', async () => {
  const closed = { by: 'server' as const, code: 1011, reason: '' };
  const fake: ReturnType<typeof engine> = engine(
    {},
    {
      'socket.connect': (params) => {
        fake.emit(changed(params.session, { state: 'closed', closed, step: 5 }));
        return view(params.session, { step: 3 });
      },
    },
  );
  open();
  await click('Connect');
  expect(await screen.findByText('The server closed the connection: 1011')).toBeInTheDocument();
  expect(screen.queryByText('Connected')).not.toBeInTheDocument();
});

it('two messages pressed in a row are both sent, in order', async () => {
  const fake = engine();
  const saved = (id: string) => ({ id, name: id, type: 'text' as const, text: `tin ${id}` });
  open(socket({ messages: [saved('một'), saved('hai')] }));
  await click('Connect');
  await screen.findByText('Connected');
  act(() => {
    screen.getByRole('button', { name: 'Send message một' }).click();
    screen.getByRole('button', { name: 'Send message hai' }).click();
  });
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(2));
  const texts = fake.paramsOf('socket.send').map(({ message }) => message.text);
  expect(texts).toEqual(['tin một', 'tin hai']);
});

it('pressing send twice while connecting connects once and sends one message', async () => {
  let answer = () => {};
  const waiting = new Promise<void>((done) => {
    answer = done;
  });
  const fake = engine({}, { 'socket.connect': ({ session }) => waiting.then(() => view(session)) });
  open(socket({ message: { type: 'text', text: 'chào' } }));
  await click('Connect and send');
  await screen.findByText('Connecting…');
  await click('Connect and send');
  answer();
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(1));
  await screen.findByText('Connected');
  expect(fake.paramsOf('socket.connect')).toHaveLength(1);
  expect(fake.paramsOf('socket.send')).toHaveLength(1);
});

it('requesting disconnect before the server answers says it is disconnecting', async () => {
  const fake = engine();
  open();
  await click('Connect');
  await screen.findByText('Connected');
  await click('Disconnect');
  expect(screen.getByText('Disconnecting…')).toBeInTheDocument();
  const closed = { by: 'app' as const, code: 1000, reason: '' };
  act(() => fake.emit(changed(fake.session(), { state: 'closed', closed })));
  expect(await screen.findByText('Disconnected')).toBeInTheDocument();
});

it('leaving the workspace or closing the window says goodbye to every server first', async () => {
  const fake = engine();
  open();
  await click('Connect');
  await screen.findByText('Connected');
  await act(sayGoodbye);
  expect(fake.paramsOf('socket.disconnect')).toEqual([
    { session: fake.session(), forget: true, code: 1001 },
  ]);
  expect(useSockets.getState().tabs).toEqual({});
});

it('after an engine restart the tab no longer claims to be connected', async () => {
  let isGone = false;
  const fake: ReturnType<typeof engine> = engine(
    {},
    { 'socket.sessions': () => (isGone ? [] : [view(fake.session())]) },
  );
  open();
  await click('Connect');
  await screen.findByText('Connected');
  isGone = true;
  await act(restore);
  expect(screen.queryByText('Connected')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Connect' })).toBeInTheDocument();
});

it('the suggested name of a saved message does not cut emoji in half', async () => {
  engine();
  const text = `${'a'.repeat(39)}😀 còn nữa`;
  open(socket({ message: { type: 'text', text } }));
  await click('Save message');
  await userEvent.keyboard('{Enter}');
  expect(current().messages[0]?.name).toBe(`${'a'.repeat(39)}😀…`);
});

it('a search result in a saved message focuses that message', async () => {
  engine();
  const saved = (id: string) => ({ id, name: id, type: 'text' as const, text: `tin ${id}` });
  open(socket({ messages: [saved('một'), saved('hai')] }));
  act(() => reveal({ id: 'chat', pointer: '/messages/1/text', from: 0, to: 3, focus: true }));
  expect(screen.getByRole('button', { name: /^hai/ })).toHaveFocus();
});

it('an unnamed saved message still has text to click and send', async () => {
  engine();
  open(socket({ messages: [{ id: 'm1', name: '', type: 'text', text: 'chào' }] }));
  const list = within(screen.getByRole('region', { name: 'Saved messages' }));
  expect(list.getByText('Untitled')).toBeVisible();
  expect(list.getByRole('button', { name: 'Send message Untitled' })).toBeEnabled();
});

it('closing the tab disconnects and drops the session', async () => {
  const fake = engine();
  open();
  tabs('chat');
  await click('Connect');
  await screen.findByText('Connected');
  act(() => tabs());
  expect(fake.paramsOf('socket.disconnect')).toEqual([{ session: fake.session(), forget: true }]);
});

it('reorder saved messages by key, and send from the list without touching the editor', async () => {
  const fake = engine();
  const saved = (id: string) => ({ id, name: id, type: 'text' as const, text: `tin ${id}` });
  open(socket({ messages: [saved('một'), saved('hai')] }));
  screen.getByRole('button', { name: /^một/ }).focus();
  await userEvent.keyboard('{Alt>}{ArrowDown}{/Alt}');
  expect(current().messages.map(({ id }) => id)).toEqual(['hai', 'một']);
  await click('Send message một');
  await waitFor(() => expect(fake.paramsOf('socket.send')).toHaveLength(1));
  expect(fake.paramsOf('socket.send')[0]).toMatchObject({ message: { text: 'tin một' } });
  expect(current().message.text).toBe('');
});

it('a connection broken by a too large message offers a button to the max message size field', async () => {
  const closed = { by: 'tooBig' as const, code: 1009, reason: 'tin 80 MB lớn hơn mức 64 MB' };
  engine({ state: 'closed', closed });
  open();
  await click('Connect');
  await click('Raise the largest message size');
  await waitFor(() =>
    expect(screen.getByLabelText('Largest message size', { selector: 'input' })).toHaveFocus(),
  );
});

it('the save message command from another section returns to Messages and opens the naming field', async () => {
  engine();
  open(socket({ message: { type: 'text', text: 'xin giá' } }));
  tabs('chat');
  useTabs.setState({ active: { type: 'item', id: 'chat' } });
  await userEvent.click(screen.getByRole('tab', { name: 'Params' }));
  act(() => runCommand('socket.saveMessage'));
  expect(screen.getByRole('textbox', { name: /New name/ })).toHaveValue('xin giá');
});

it("a connection failing on the collection's own proxy opens that collection's settings", async () => {
  const settings = { ...blankSettings(), proxy: { mode: 'custom' as const, url: 'p.test:1' } };
  engine({}, { 'item.lineage': () => [{ id: 'kho', name: 'Kho', settings }] as never });
  fillWorld([
    { id: 'kho', open: true, doc: { kind: 'collection', ...blankCollection('Kho'), settings } },
    { id: 'a', parent: 'kho', open: true, doc: socket() },
  ]);
  const error = { kind: 'proxy', code: '', message: 'hỏng', hint: null, barred: null } as const;
  const shown = renderHook(() => useSection('group', 'kho', 'overview'));
  fixesFor('a', { error, response: null } as SendReport)[0]?.run();
  await waitFor(() => expect(shown.result.current[0]).toBe('settings'));
});

it('not signed in to an external store, the handshake error offers signing in', () => {
  const keystore = { store: 'Vault công ty', item: 'Khóa prod' };
  fillWorld([{ id: 'chat', doc: socket(), open: true }]);
  const report = sendReport({
    state: 'notSent',
    response: null,
    error: { kind: 'keystoreSignIn', code: '', message: 'x', hint: null, barred: null, keystore },
  });
  const labels = fixesFor('chat', report).map(({ label }) => label);
  expect(labels).toEqual(['Sign in and send again', 'Open the store']);
});

it('refused for a long-held value, it fetches a new one and reconnects', async () => {
  const report = sendReport({ stale: [{ name: 'Khóa prod', age: 180_000 }], hops: [] });
  const refused = { ...report, response: { ...report.response, status: 401, reason: 'No' } };
  const fake = engine({ state: 'closed', since: null, report: refused as SocketView['report'] });
  open();
  await click('Connect');
  expect(
    await screen.findByText(/“Khóa prod” was fetched from the store 3 minutes ago/),
  ).toBeInTheDocument();
  await click('Fetch a fresh value and send again');
  await waitFor(() => expect(fake.paramsOf('socket.connect')).toHaveLength(2));
  expect(fake.paramsOf('request.send')).toEqual([]);
});

it('the New WebSocket command opens an empty draft', () => {
  engine();
  fillWorld([]);
  runCommand('socket.new');
  const made = Object.values(useDocs.getState().docs).map(({ doc }) => doc.kind);
  expect(made).toEqual(['websocket']);
});

it('a refused HTTP request to ws:// offers switching kind at the error', () => {
  engine();
  fillWorld([]);
  const id = newRequest({ url: '{{host}}' });
  editDoc<'request'>(id, { url: 'ws://a.test' });
  const error = { code: 'ERR_INVALID_PROTOCOL' } as SendReport['error'];
  const fixes = contributions('sendFixes').flatMap(({ steps }) =>
    steps(id, { error } as SendReport),
  );
  expect(fixes.map(({ label }) => label)).toEqual(['Change to WebSocket']);
  act(() => fixes[0]?.run());
  expect(docOf(id)?.doc).toMatchObject({ kind: 'websocket', url: 'ws://a.test' });
});

it('an HTTP request with a ws:// address suggests switching to WebSocket', async () => {
  engine();
  fillWorld([]);
  const id = newRequest({ url: 'ws://a.test/chat' });
  function Active() {
    const Editor = useDocs(({ docs }) => editorFor(docs[id]?.doc.kind ?? 'request'));
    return Editor ? <Editor id={id} /> : null;
  }
  render(<Active />);
  expect(screen.getByText('This is a WebSocket URL')).toBeInTheDocument();
  await click('Change to WebSocket');
  expect(docOf(id)?.doc).toMatchObject({ kind: 'websocket', url: 'ws://a.test/chat' });
});
