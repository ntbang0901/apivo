import { act, render, renderHook, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { GrpcDefinitionView, GrpcDoc, SendReport } from '@/engine/api';
import { register } from '@/shell/registry';
import { blankCollection, blankSettings } from '@/state/blank';
import { docOf, useDoc } from '@/state/docs';
import { sayGoodbye } from '@/state/farewell';
import { showSection, useSection } from '@/state/sections';
import { carry, useSends } from '@/state/send';
import { EMPTY, newDraft, useTabs } from '@/state/tabs';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { definitionView, grpcResult, method, orderShape } from '../../../tests/grpc';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { Failed } from './answer/Failed';
import { blankGrpc } from './blank';
import { useCalls } from './calls';
import { readDefinition, useDefinitions } from './definitions';
import { GrpcEditor } from './GrpcEditor';
import { grpc } from './index';
import { MessageSection } from './message/MessageSection';

register(grpc);

let engine: FakeEngine;
let view: GrpcDefinitionView;
let answer: (report: SendReport) => void;

const now = (id: string) => docOf(id)?.doc as unknown as GrpcDoc;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const rows = () => screen.findAllByRole('option', { hidden: true });

function Editor({ id }: { id: string }) {
  return useDoc(id) ? <GrpcEditor id={id} /> : null;
}

function show(change: Partial<GrpcDoc> = {}): string {
  const id = newDraft(blankGrpc({ url: 'localhost:50051', ...change }));
  useTabs.setState({ active: { type: 'item', id } });
  render(
    <>
      <Editor id={id} />
      <ToastHost />
    </>,
  );
  return id;
}

/** The Message section only: the address bar reading definitions is replaced by this call. */
function showMessage(change: Partial<GrpcDoc>): void {
  const id = newDraft(blankGrpc({ url: 'localhost:50051', ...change }));
  render(<MessageSection id={id} />);
  void readDefinition(id);
}

/**
 * jsdom gives everything zero size, so clicking the field hits the divider; place the cursor straight in the
 * field.
 */
async function typeAddress(url: string): Promise<void> {
  act(() => screen.getByRole('combobox', { name: 'URL' }).focus());
  await userEvent.paste(url);
  await userEvent.tab();
}

beforeEach(() => {
  document.documentElement.lang = 'en';
  view = definitionView();
  useCalls.setState({ running: {}, logs: {}, chosen: {} });
  useDefinitions.setState({}, true);
  engine = fakeEngine({
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'item.lineage': () => [],
    'grpc.definition': () => view,
    'grpc.shape': () => orderShape,
    'grpc.sample': () => '{"order_id": "a"}',
    'grpc.call': () =>
      new Promise<SendReport>((resolve) => {
        answer = resolve;
      }),
  });
  fillWorld();
});

describe('the gRPC address bar', () => {
  it('leaving the address field asks the server for the method list', async () => {
    show({ url: '' });
    await typeAddress('localhost:50051');
    await waitFor(() =>
      expect(engine.paramsOf('grpc.definition')).toContainEqual(
        expect.objectContaining({ ask: true, auto: true }),
      ),
    );
  });

  it('a server answering slower than the cached read still delivers the method list', async () => {
    const empty = definitionView({ services: [], key: undefined });
    let reply: (view: GrpcDefinitionView) => void = () => {};
    let kept = empty;
    engine = fakeEngine({
      'grpc.definition': ({ ask }) =>
        ask
          ? new Promise<GrpcDefinitionView>((resolve) => {
              reply = (found) => {
                kept = found;
                resolve(found);
              };
            })
          : kept,
    });
    const id = show({ url: '' });
    await waitFor(() => expect(useDefinitions.getState()[id]?.view).toBeDefined());
    await typeAddress('localhost:50051');
    // The read of the kept copy after typing runs while the server has not answered.
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)));
    await act(async () => reply(view));
    await waitFor(() => expect(useDefinitions.getState()[id]?.view?.services).toHaveLength(1));
  });

  it('choosing a method fills the empty field with a sample message', async () => {
    const id = show();
    await userEvent.click(button(/^gRPC method/));
    const found = await rows();
    expect(found.map((row) => row.textContent)).toEqual([
      'CreateunaryTạo đơn.',
      'Watchserver streamingTheo dõi đơn.',
      'Chatbidirectional',
    ]);
    await userEvent.click(found[0] as HTMLElement);
    expect(now(id).method).toBe('shop.v1.Orders/Create');
    await waitFor(() => expect(now(id).messages[0]?.text).toBe('{"order_id": "a"}'));
  });

  it('a deprecated method says so in words, not struck through like a missing one', async () => {
    view = definitionView({
      services: [
        { name: 'shop.v1.Orders', comment: '', methods: [method('Old', { deprecated: true })] },
      ],
    });
    show({ method: 'shop.v1.Orders/Old' });
    await userEvent.click(button(/^gRPC method/));
    expect((await rows())[0]).toHaveTextContent('deprecated');
  });

  it('a chosen method without a definition says so and offers to ask the server right there', async () => {
    view = definitionView({ services: [] });
    showMessage({ method: 'shop.v1.Orders/Create' });
    expect(screen.queryByText('Choose a method to know the message type')).toBeNull();
    await screen.findByText('The message type of this method is not known yet');
    view = definitionView({ services: [], error: 'không kết nối được tới máy đó' });
    await userEvent.click(button('Load the definition'));
    await screen.findByText('Không kết nối được tới máy đó');
    expect(engine.paramsOf('grpc.definition').at(-1)).toMatchObject({ ask: true });
  });

  it('a method no longer in the definition is said so in the editor', async () => {
    showMessage({ method: 'shop.v1.Orders/Gone' });
    await screen.findByText('The definition has no such method');
  });

  it('search for a method and choose it by keyboard', async () => {
    const id = show({ messages: [{ name: '', text: '{}' }] });
    await userEvent.click(button(/^gRPC method/));
    await rows();
    await userEvent.keyboard('dõi{Enter}');
    expect(now(id).method).toBe('shop.v1.Orders/Watch');
    expect(engine.paramsOf('grpc.sample')).toEqual([]);
  });

  it('with a list, typing that matches nothing leaves Enter not changing the method', async () => {
    const id = show({ method: 'shop.v1.Orders/Create', messages: [{ name: '', text: '{}' }] });
    await userEvent.click(button(/^gRPC method/));
    await rows();
    await userEvent.keyboard('khôngcómethodnày{Enter}');
    await screen.findByText('No method matches');
    expect(now(id).method).toBe('shop.v1.Orders/Create');
  });

  it('without a list, Enter accepts a hand-typed method name', async () => {
    view = definitionView({ services: [] });
    const id = show();
    await userEvent.click(button(/^gRPC method/));
    await userEvent.keyboard('shop.v1.Orders/Create{Enter}');
    expect(now(id).method).toBe('shop.v1.Orders/Create');
  });

  it('a method list failing because of TLS offers a retry right under the error', async () => {
    view = definitionView({
      services: [],
      error: 'server đóng kết nối ngay, có thể nó cần TLS',
      hint: { kind: 'useTls' },
    });
    const id = show();
    await userEvent.click(button(/^gRPC method/));
    await userEvent.click(await screen.findByRole('button', { name: 'Retry with TLS' }));
    expect(now(id).url).toBe('grpcs://localhost:50051');
    await waitFor(() =>
      expect(engine.paramsOf('grpc.definition').at(-1)).toMatchObject({
        ask: true,
        request: { doc: { url: 'grpcs://localhost:50051' } },
      }),
    );
  });

  it('a scheme from a variable offers no TLS switch, since editing here would break the address', async () => {
    view = definitionView({
      services: [],
      error: 'server này không dùng TLS',
      hint: { kind: 'usePlain' },
      address: { reading: null, variable: 'shop', missing: [], error: null },
    });
    const id = show({ url: '{{shop}}', method: 'shop.v1.Orders/Create' });
    await waitFor(() => expect(useDefinitions.getState()[id]?.view).toBeDefined());
    await userEvent.click(button(/^gRPC method/));
    await screen.findByText('Server này không dùng TLS', { selector: 'p' });
    expect(screen.queryByRole('button', { name: 'Retry without TLS' })).toBeNull();
  });

  it('the lock button says why it guesses so, and pressing writes the scheme into the address', async () => {
    const id = show();
    const lock = await screen.findByRole('button', {
      name: 'Gọi không TLS, địa chỉ là máy này. Click to call over TLS.',
    });
    await userEvent.click(lock);
    expect(now(id).url).toBe('grpcs://localhost:50051');
  });

  it('with a scheme from a variable the lock button cannot change it', async () => {
    view = definitionView({
      address: {
        reading: { tls: true, written: true, reason: 'địa chỉ ghi grpcs://' },
        variable: 'shop',
        missing: [],
        error: null,
      },
    });
    const id = show({ url: '{{shop}}' });
    const lock = await screen.findByRole('button', { name: /URL comes from variable shop/ });
    await userEvent.click(lock);
    expect(now(id).url).toBe('{{shop}}');
  });
});

describe('calling', () => {
  it('bidirectional stream: call, send messages, end sending, get the result', async () => {
    const id = show({
      method: 'shop.v1.Orders/Chat',
      messages: [{ name: '', text: '{"order_id": "1"}' }],
    });
    await screen.findByText('bidirectional');
    await userEvent.click(button('Invoke'));
    await userEvent.click(await screen.findByRole('button', { name: /^Send message/ }));
    const [call] = engine.paramsOf('grpc.call');
    expect(call?.log).toContain(id);
    expect(call).toMatchObject({ request: { doc: { url: 'localhost:50051' } } });
    expect(engine.paramsOf('grpc.say')).toEqual([{ send: call?.send, text: '{"order_id": "1"}' }]);

    await userEvent.click(button('Finish sending'));
    expect(engine.paramsOf('grpc.finish')).toEqual([{ send: call?.send }]);
    expect(screen.queryByRole('button', { name: /^Send message/ })).toBeNull();

    await act(async () => answer(sendReport({ grpc: grpcResult({ kind: 'bidi' }) })));
    expect(button('Invoke')).toBeVisible();
  });

  it('without a definition it can still call and cancel at once; Send message appears once the stream opens', async () => {
    let kept = definitionView({ services: [], key: undefined });
    engine = fakeEngine({
      'grpc.definition': () => kept,
      'grpc.call': () => new Promise<SendReport>(() => {}),
    });
    show({ method: 'shop.v1.Orders/Chat' });
    await userEvent.click(button('Invoke'));
    expect(await screen.findByRole('button', { name: /^Cancel/ })).toBeVisible();
    expect(screen.queryByRole('button', { name: /^Send message/ })).toBeNull();
    expect(engine.paramsOf('grpc.definition')).not.toContainEqual(
      expect.objectContaining({ ask: true }),
    );
    kept = view;
    const log = engine.paramsOf('grpc.call')[0]?.log ?? '';
    await act(async () => engine.emit({ type: 'liveChanged', log, total: 1, last: 1, dropped: 0 }));
    expect(await screen.findByRole('button', { name: /^Send message/ })).toBeVisible();
    expect(screen.getByRole('tab', { name: 'Messages' })).toHaveAttribute('aria-selected', 'true');
  });

  it('a draft saved in the middle of a call takes the answer and the history with it', async () => {
    const id = show({ method: 'shop.v1.Orders/Create' });
    await screen.findByText('unary');
    await userEvent.click(button('Invoke'));
    await waitFor(() => expect(engine.paramsOf('grpc.call')).toHaveLength(1));
    act(() => carry(id, 'saved'));
    expect(useSends.getState().sending.saved).toBeDefined();
    await act(async () => answer(sendReport({ id: 'new' })));
    await waitFor(() =>
      expect(engine.paramsOf('history.adopt')).toEqual([{ from: id, to: 'saved' }]),
    );
    expect(useSends.getState().reports.saved?.id).toBe('new');
    expect(useSends.getState().sending.saved).toBeUndefined();
  });

  it('says which external store it is waiting for while reading a value', async () => {
    show({ method: 'shop.v1.Orders/Chat' });
    await screen.findByText('bidirectional');
    await userEvent.click(button('Invoke'));
    await screen.findByRole('button', { name: /^Cancel/ });
    const send = engine.paramsOf('grpc.call')[0]?.send ?? '';
    act(() => engine.emit({ type: 'readingStore', send, store: 'Vault', done: false }));
    expect(screen.getByText('Reading a value from “Vault”…')).toBeInTheDocument();
    act(() => engine.emit({ type: 'readingStore', send, store: 'Vault', done: true }));
    expect(screen.queryByText(/Reading a value from/)).toBeNull();
  });

  it('leaving the workspace or closing the window cancels open calls', async () => {
    show({ method: 'shop.v1.Orders/Chat' });
    await screen.findByText('bidirectional');
    await userEvent.click(button('Invoke'));
    await screen.findByRole('button', { name: /^Cancel/ });
    await act(sayGoodbye);
    const [call] = engine.paramsOf('grpc.call');
    expect(engine.paramsOf('request.cancel')).toContainEqual({ send: call?.send });
  });

  it('a finished stream stays on the message list even if another section was viewed last time', async () => {
    const id = show({ method: 'shop.v1.Orders/Chat' });
    act(() => showSection('grpc-response', id, 'grpc-network'));
    await screen.findByText('bidirectional');
    await userEvent.click(button('Invoke'));
    await screen.findByRole('button', { name: /^Cancel/ });
    await act(async () => answer(sendReport({ grpc: grpcResult({ kind: 'bidi' }) })));
    expect(screen.getByRole('tab', { name: 'Messages' })).toHaveAttribute('aria-selected', 'true');
  });

  it('a failed call shows why, whatever section is viewed, and leads to the fix', async () => {
    const id = show({ method: 'shop.v1.Orders/Create' });
    act(() => showSection('grpc-response', id, 'grpc-network'));
    await screen.findByText('unary');
    await userEvent.click(button('Invoke'));
    await act(async () =>
      answer(
        sendReport({
          state: 'notSent',
          response: null,
          error: {
            kind: 'other',
            code: '',
            message: 'chưa chọn method',
            hint: null,
            barred: null,
            keystore: null,
          },
        }),
      ),
    );
    expect(screen.getByText('Chưa chọn method')).toBeVisible();
    await userEvent.click(button('See how to fix it'));
    expect(screen.getByRole('tab', { name: 'Response' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByRole('button', { name: 'Invoke again' })).toBeVisible();
  });

  it('a failure from the definition offers to open the Definition section', async () => {
    show({ url: '{{shop}}', method: 'shop.v1.Orders/Create' });
    await screen.findByText('unary');
    await userEvent.click(button('Invoke'));
    await act(async () =>
      answer(
        sendReport({
          state: 'notSent',
          response: null,
          grpc: grpcResult({ hint: { kind: 'definition' } }),
          error: {
            kind: 'other',
            code: '',
            message: 'server không bật reflection',
            hint: null,
            barred: null,
            keystore: null,
          },
        }),
      ),
    );
    await userEvent.click(button('Open Definition'));
    expect(screen.getByRole('tab', { name: 'Definition' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
  });

  it('a server rejecting a long-held value offers to fetch a new one and call again', async () => {
    show({ method: 'shop.v1.Orders/Create' });
    await screen.findByText('unary');
    await userEvent.click(button('Invoke'));
    const refused = grpcResult({ code: 16, name: 'UNAUTHENTICATED' });
    const stale = [{ name: 'Khóa prod', age: 180_000 }];
    await act(async () => answer(sendReport({ grpc: refused, stale })));
    expect(screen.getByText(/“Khóa prod” was fetched from the store 3 minutes ago/)).toBeVisible();
    await userEvent.click(button('Fetch a fresh value and send again'));
    await waitFor(() => expect(engine.paramsOf('grpc.call')).toHaveLength(2));
    expect(engine.paramsOf('request.send')).toEqual([]);
  });

  it('a running unary call only has Cancel', async () => {
    show({ method: 'shop.v1.Orders/Create' });
    await screen.findByText('unary');
    await userEvent.click(button('Invoke'));
    await userEvent.click(await screen.findByRole('button', { name: /^Cancel/ }));
    expect(screen.queryByRole('button', { name: /^Send message/ })).toBeNull();
    const [call] = engine.paramsOf('grpc.call');
    expect(engine.paramsOf('request.cancel')).toEqual([{ send: call?.send }]);
  });

  it('closing a tab with an open stream cancels the call', async () => {
    const id = show({ method: 'shop.v1.Orders/Chat' });
    // jsdom has no real tab panels, so the open tab is put into the model by hand.
    const tab = { id: `item:${id}`, data: { type: 'item' as const, id } };
    const root = { type: 'tabset' as const, id: 'main', tabs: [tab] };
    act(() => useTabs.setState({ model: { ...EMPTY, root } }));
    await screen.findByText('bidirectional');
    await userEvent.click(button('Invoke'));
    await screen.findByRole('button', { name: /^Cancel/ });
    expect(engine.paramsOf('request.cancel')).toEqual([]);
    act(() => useTabs.setState({ model: EMPTY, active: null }));
    await waitFor(() => expect(engine.paramsOf('request.cancel')).toHaveLength(1));
  });
});

it("a call failing on the collection's own proxy opens that collection's settings", async () => {
  const settings = { ...blankSettings(), proxy: { mode: 'custom' as const, url: 'p.test:1' } };
  engine = fakeEngine({
    'variables.visible': () => [],
    'item.lineage': () => [{ id: 'kho', name: 'Kho', settings }] as never,
  });
  fillWorld([
    { id: 'kho', open: true, doc: { kind: 'collection', ...blankCollection('Kho'), settings } },
    { id: 'a', parent: 'kho', open: true, doc: blankGrpc() },
  ]);
  register({
    id: 'thử',
    groupSections: [
      { id: 'settings', title: () => 'x', order: 1, component: () => null, holds: ['settings'] },
    ],
  });
  const error = {
    kind: 'proxy',
    code: '',
    message: 'hỏng',
    hint: null,
    barred: null,
    keystore: null,
  } as const;
  const shown = renderHook(() => useSection('group', 'kho', 'overview'));
  render(<Failed id="a" report={sendReport({ state: 'failed', response: null, error })} />);
  await userEvent.click(button('Open proxy settings'));
  await waitFor(() => expect(shown.result.current[0]).toBe('settings'));
});
