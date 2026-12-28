import { undo } from '@codemirror/commands';
import { EditorView } from '@codemirror/view';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { Doc, GrpcDoc, RequestDoc } from '@/engine/api';
import { platform } from '@/platform';
import { register } from '@/shell/registry';
import { blankCollection, blankFolder, blankRequest } from '@/state/blank';
import { docOf, editDoc, newRequest, useDoc } from '@/state/docs';
import { isUntouched } from '@/state/drafts';
import { newDraft } from '@/state/tabs';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { definitionView, method } from '../../../tests/grpc';
import { fillWorld } from '../../../tests/world';
import { otherKinds } from '../request/otherKinds';
import { KindMenu } from './address/KindMenu';
import { blankGrpc } from './blank';
import { DefinitionEditor } from './definition/DefinitionEditor';
import { DefinitionSection } from './definition/DefinitionSection';
import { GroupSection } from './definition/GroupSection';
import { useDefinitions } from './definitions';
import { grpc } from './index';
import { ComposedList } from './message/ComposedList';
import { MessageSection } from './message/MessageSection';
import { fillSample, setMessage } from './message/sample';
import { MetadataSection } from './sections/MetadataSection';
import { SettingsSection } from './sections/SettingsSection';
import { chooseMessage } from './sending';

register(grpc);

const now = (id: string) => docOf(id)?.doc as unknown as GrpcDoc;
const http = (id: string) => docOf(id)?.doc as unknown as RequestDoc;

beforeEach(() => {
  document.documentElement.lang = 'en';
  fakeEngine({ 'variables.visible': () => [], 'item.lineage': () => [] });
  fillWorld();
});

async function toHttp(id: string): Promise<void> {
  render(
    <>
      <KindMenu id={id} />
      <ToastHost />
    </>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Request type: gRPC' }));
  await userEvent.click(await screen.findByRole('menuitem', { name: 'HTTP' }));
}

describe('đổi giữa HTTP và gRPC khi chưa lưu', () => {
  it('giữ địa chỉ, header, xác thực và body JSON', () => {
    const id = newRequest({
      url: 'https://api.shop.test:443',
      headers: [{ name: 'x-id', value: '1', enabled: true, description: '' }],
      auth: { type: 'bearer', token: '{{t}}' },
      body: { ...blankRequest().body, type: 'json', text: '{"order_id":"1"}' },
    });
    const change = otherKinds(id).find(
      (one) => one && one !== '-' && 'onSelect' in one && one.label === 'gRPC request',
    );
    (change as { onSelect: () => void }).onSelect();
    expect(now(id)).toMatchObject({
      kind: 'grpc',
      url: 'https://api.shop.test:443',
      metadata: [{ name: 'x-id', value: '1' }],
      auth: { type: 'bearer', token: '{{t}}' },
      messages: [{ name: '', text: '{"order_id":"1"}' }],
    });
  });

  it('nháp gRPC còn trống đổi sang HTTP vẫn là nháp trống', async () => {
    const id = newDraft(blankGrpc(), null, { blank: true });
    await toHttp(id);
    const open = docOf(id);
    expect(open?.doc.kind).toBe('request');
    expect(open && isUntouched(open)).toBe(true);
  });

  it('scheme của gRPC đổi theo, và hoàn tác giữ chữ gõ sau khi đổi', async () => {
    const id = newDraft(blankGrpc({ url: 'grpcs://shop.test', method: 'a.B/C' }));
    await toHttp(id);
    expect(http(id).url).toBe('https://shop.test');
    editDoc<'request'>(id, { url: 'https://shop.test/v2' });
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now(id)).toMatchObject({ kind: 'grpc', method: 'a.B/C', url: 'https://shop.test/v2' });
  });
});

function Metadata({ id }: { id: string }) {
  return useDoc(id) ? <MetadataSection id={id} /> : null;
}

const row = (name: string, value: string) => ({ name, value, enabled: true, description: '' });

describe('bảng metadata', () => {
  it('báo dòng gRPC tự đặt, chữ có dấu, và đổi giá trị -bin sang base64', async () => {
    const id = newDraft(
      blankGrpc({
        metadata: [row('grpc-timeout', '1'), row('x-ghi-chu', 'đơn'), row('x-raw-bin', 'đơn')],
      }),
    );
    render(<Metadata id={id} />);
    expect(screen.getByTitle(/gRPC sets this name itself/)).toBeInTheDocument();
    expect(screen.getByTitle(/Metadata values must be plain ASCII/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Convert this text to base64' }));
    expect(now(id).metadata[2]?.value).toBe('xJHGoW4=');
    await userEvent.click(
      screen.getByRole('button', { name: 'Change to x-ghi-chu-bin with a base64 value' }),
    );
    expect(now(id).metadata[1]).toMatchObject({ name: 'x-ghi-chu-bin', value: 'xJHGoW4=' });
  });

  it('tên viết thường, trừ tên biến nằm trong đó', async () => {
    const id = newDraft(blankGrpc({ metadata: [row('', '1')] }));
    render(<Metadata id={id} />);
    const [name] = screen.getAllByRole('combobox', { name: /Name/ });
    act(() => name?.focus());
    await userEvent.paste('X-{{TenCot}}-ID');
    expect(now(id).metadata[0]?.name).toBe('x-{{TenCot}}-id');
  });

  it.each([
    ['aGVsbG8', true],
    ['aGVsbG8=', true],
    ['hello', false],
  ])('giá trị -bin %s đúng hay sai như phần ruột đọc', (value, right) => {
    const id = newDraft(blankGrpc({ metadata: [row('x-raw-bin', value)] }));
    render(<Metadata id={id} />);
    const fix = screen.queryByRole('button', { name: 'Convert this text to base64' });
    expect(fix === null).toBe(right);
  });

  it('tên có dấu thì nói tên sai, không mời đổi sang một tên vẫn sai', () => {
    const id = newDraft(blankGrpc({ metadata: [row('x-người-dùng', 'Lan có dấu')] }));
    render(<Metadata id={id} />);
    expect(
      screen.getByText(
        "Name x-người-dùng can only use unaccented letters, digits and - _ . so the call can't be made yet.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /base64/ })).toBeNull();
    expect(screen.getByTitle(/Metadata names can only use/)).toBeInTheDocument();
  });
});

function Settings({ id }: { id: string }) {
  return useDoc(id) ? <SettingsSection id={id} /> : null;
}

describe('cài đặt', () => {
  it('số quá lớn dừng ở mức phần ruột đọc được', async () => {
    const id = newDraft(blankGrpc());
    render(<Settings id={id} />);
    for (const name of ['Deadline', 'Largest received message']) {
      await userEvent.type(screen.getByRole('textbox', { name }), '99999999999999999999');
    }
    expect(now(id).options).toMatchObject({
      deadlineMs: 4_294_967_295,
      maxMessageMb: 4_294_967_295,
    });
  });
});

describe('message mẫu', () => {
  it('đổi method thì mẫu chưa sửa đổi theo, chữ đã soạn thì để nguyên', async () => {
    let sample = '{"order_id": ""}';
    fakeEngine({ 'grpc.sample': () => sample });
    const id = newDraft(blankGrpc());
    useDefinitions.setState({ [id]: { view: definitionView(), loading: false, failed: null } });
    await fillSample(id, method('Create'));
    sample = '{"limit": 0}';
    await fillSample(id, method('Watch'));
    expect(now(id).messages[0]?.text).toBe('{"limit": 0}');
    setMessage(id, 0, { text: '{"limit": 5}' });
    await fillSample(id, method('Create'));
    expect(now(id).messages[0]?.text).toBe('{"limit": 5}');
  });

  it('method một-một thì điền vào tin đang hiện, không đụng tin đã ẩn của luồng', async () => {
    fakeEngine({ 'grpc.sample': () => '{"order_id": ""}' });
    const text = (value: string) => ({ name: '', text: value });
    const id = newDraft(blankGrpc({ messages: [text('một'), text('hai'), text('ba')] }));
    useDefinitions.setState({ [id]: { view: definitionView(), loading: false, failed: null } });
    chooseMessage(id, 2);
    await fillSample(id, method('Create'), true);
    expect(now(id).messages.map((message) => message.text)).toEqual([
      '{"order_id": ""}',
      'hai',
      'ba',
    ]);
  });
});

function Composed({ id }: { id: string }) {
  return useDoc(id) ? <ComposedList id={id} chosen={0} /> : null;
}

describe('tin đã soạn', () => {
  it('hoàn tác xóa chỉ đưa tin đã xóa về, giữ chữ sửa sau đó', async () => {
    const id = newDraft(
      blankGrpc({
        messages: [
          { name: 'A', text: 'a' },
          { name: 'B', text: 'b' },
        ],
      }),
    );
    render(
      <>
        <Composed id={id} />
        <ToastHost />
      </>,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Delete B' }));
    editDoc<'grpc'>(id, { messages: [{ name: 'A', text: 'a đã sửa' }] });
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now(id).messages).toEqual([
      { name: 'A', text: 'a đã sửa' },
      { name: 'B', text: 'b' },
    ]);
  });
});

describe('hoàn tác trong ô soạn', () => {
  it('xóa tin đang soạn rồi hoàn tác trong ô không chép chữ của tin đã xóa đè tin khác', async () => {
    const id = newDraft(
      blankGrpc({
        messages: [
          { name: 'A', text: '{"a": 1}' },
          { name: 'B', text: '{"b": 2}' },
        ],
      }),
    );
    render(<MessageSection id={id} />);
    await userEvent.click(screen.getByRole('button', { name: 'Delete A' }));
    const editor = EditorView.findFromDOM(screen.getByRole('textbox', { name: 'Message' }));
    if (!editor) throw new Error('chưa có ô soạn');
    undo(editor);
    expect(now(id).messages).toEqual([{ name: 'B', text: '{"b": 2}' }]);
    expect(editor.dom.isConnected ? editor.state.doc.toString() : '').not.toBe('{"a": 1}');
  });
});

describe('dùng định nghĩa cho cả collection', () => {
  it('hoàn tác được, trả lại định nghĩa collection đang có', async () => {
    const files = (name: string) => ({
      definition: { reflection: false, files: [name], importPaths: [] },
    });
    const shop = { kind: 'collection' as const, ...blankCollection('Cửa hàng') };
    const own = files('proto/moi.proto');
    let saved = { ...shop, grpc: files('proto/cu.proto') } as Doc;
    fakeEngine({
      'variables.visible': () => [],
      'item.lineage': () => [],
      'item.read': ({ id }) => ({
        id,
        kind: saved.kind,
        path: '',
        ancestors: [],
        doc: saved,
        revision: '1',
      }),
      'item.save': ({ doc }) => {
        saved = doc;
        return { revision: '1' };
      },
      'grpc.definition': () => definitionView(),
    });
    fillWorld([
      { id: 'shop', doc: shop },
      { id: 'don', doc: blankGrpc(own), parent: 'shop', open: true },
    ]);
    render(
      <>
        <DefinitionSection id="don" />
        <ToastHost />
      </>,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Use for the whole collection' }));
    await waitFor(() => expect(now('don').definition).toBeNull());
    expect(saved).toMatchObject({ grpc: own });
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(saved).toMatchObject({ grpc: files('proto/cu.proto') }));
    expect(now('don')).toMatchObject(own);
  });
});

describe('định nghĩa protobuf', () => {
  it('collection không có cấp trên để theo, folder thì có', async () => {
    fakeEngine({ 'grpc.definition': () => definitionView() });
    fillWorld([
      { id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') }, open: true },
      { id: 'kho', doc: { kind: 'folder', ...blankFolder('Kho') }, parent: 'shop', open: true },
    ]);
    const source = () => screen.getByRole('combobox', { name: 'Get the definition from' });
    const { rerender } = render(<GroupSection id="shop" />);
    expect(source()).toHaveTextContent('Not set');
    expect(screen.queryByText('This level sets nothing')).toBeNull();
    rerender(<GroupSection id="kho" />);
    expect(source()).toHaveTextContent('Inherit');
  });

  it('file thiếu import thì có nút chọn thư mục chứa nó, chỉ chép phần cần', async () => {
    const engine = fakeEngine({
      'grpc.add': () => ({
        files: [],
        importPaths: ['proto/chung'],
        conflicts: [],
        missed: [],
      }),
    });
    platform.pickFolder = async () => '/ngoai/chung';
    let saved: unknown;
    render(
      <DefinitionEditor
        value={{ reflection: false, files: ['proto/shop.proto'], importPaths: [] }}
        onChange={(value) => {
          saved = value;
        }}
        above=""
        problems={[
          {
            file: 'shop.proto',
            line: 3,
            column: 1,
            text: 'không thấy file',
            missing: 'common/page.proto',
          },
        ]}
      />,
    );
    await userEvent.click(
      screen.getByRole('button', { name: 'Choose the folder that contains common/page.proto' }),
    );
    await waitFor(() =>
      expect(saved).toMatchObject({ files: ['proto/shop.proto'], importPaths: ['proto/chung'] }),
    );
    expect(engine.paramsOf('grpc.add')).toEqual([
      { paths: ['/ngoai/chung'], missing: ['common/page.proto'] },
    ]);
  });
});

it('mẫu header chèn được vào metadata và hoàn tác được, tên viết thường như dòng gõ tay', async () => {
  const row = (name: string, value: string) => ({ name, value, enabled: true, description: '' });
  const before = row('x-ma', '1');
  const headers = [row('X-Ma', '2'), row('X-Nguon', '{{nguon}}')];
  fakeEngine({
    'variables.visible': () => [],
    'item.lineage': () => [],
    'presets.list': () => [{ id: 'm', name: 'Nội bộ', headers }],
  });
  const id = newDraft(blankGrpc({ metadata: [before] }));
  render(
    <>
      <MetadataSection id={id} />
      <DialogHost />
      <ToastHost />
    </>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Insert preset…' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Insert preset Nội bộ' }));
  await waitFor(() =>
    expect(now(id).metadata).toEqual([row('x-ma', '2'), row('x-nguon', '{{nguon}}')]),
  );
  await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(now(id).metadata).toEqual([before]);
});
