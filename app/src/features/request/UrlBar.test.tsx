import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AuthDoc, CurlNote, RequestDoc, UrlSuggestion } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankCollection, blankField, blankRequest, blankSettings } from '@/state/blank';
import { docOf, forgetDoc, newRequest, useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { ToastHost } from '@/ui/toast';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { isCurl } from './curl';
import { send, UrlBar } from './UrlBar';

const read = blankRequest({ method: 'POST', url: 'https://a.test/đơn-hàng' });
const suggestions: UrlSuggestion[] = [
  {
    method: 'POST',
    url: 'https://api.shop.test/orders',
    source: { type: 'item', id: 'create', path: ['Cửa hàng', 'Đơn', 'Tạo đơn'] },
  },
  {
    method: 'GET',
    url: 'https://shop.test/books?key=•••',
    source: { type: 'history', id: 7, at: Date.now() - 2 * 3_600_000 },
  },
];

let engine: FakeEngine;
let parsed: { requests: RequestDoc[]; notes: CurlNote[] };
let shopAuth: AuthDoc | null;

const now = (id: string) => docOf(id)?.doc as unknown as RequestDoc;
const input = () => screen.getByRole('combobox', { name: 'URL' });
/** jsdom chưa biết mở popover nên coi danh sách là đang ẩn. */
const rows = () => screen.findAllByRole('option', { hidden: true });
const others = (id: string) => Object.keys(useDocs.getState().docs).filter((one) => one !== id);

function show(request: Partial<RequestDoc> = {}): string {
  const id = newRequest(request, 'shop');
  render(
    <>
      <UrlBar id={id} />
      <ToastHost />
    </>,
  );
  return id;
}

async function paste(text: string): Promise<void> {
  await userEvent.click(input());
  await userEvent.paste(text);
}

beforeEach(() => {
  document.documentElement.lang = 'en';
  parsed = { requests: [read], notes: [] };
  shopAuth = null;
  engine = fakeEngine({
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'item.lineage': () => [
      {
        id: 'shop',
        kind: 'collection',
        name: 'Cửa hàng',
        headers: [],
        auth: shopAuth,
        scripts: { beforeRequest: '', afterResponse: '' },
        checks: [],
        settings: blankSettings(),
      },
    ],
    'curl.parse': () => parsed,
    'suggest.urls': () => suggestions,
    'suggest.request': () => ({
      doc: { ...read, headers: [blankField({ name: 'X-Client', value: 'web' })] },
      parent: 'other',
    }),
  });
  fillWorld([
    { id: 'shop', doc: { kind: 'collection', ...blankCollection('Cửa hàng') } },
    { id: 'other', doc: { kind: 'collection', ...blankCollection('Kho') } },
  ]);
});

describe('nhận ra lệnh cURL', () => {
  it.each([
    'curl https://a.test',
    '  $ curl -X POST a.test',
    '# Tạo đơn\n\ncurl a.test',
    'curl.exe "https://a.test"',
    'PS C:\\Users\\Bưởi> curl.exe a.test',
    'C:\\> curl a.test',
    'an@may ~/kho % curl a.test',
    'root@may:/# curl a.test',
    '➜  kho git:(main) ✗ curl a.test',
    "curl \\\n  'https://a.test'",
  ])('%s', (text) => expect(isCurl(text)).toBe(true));

  it.each([
    '',
    'curl',
    'https://a.test/curl x',
    'curly braces',
    '# curl a.test',
    'dùng curl để gọi',
    'an@a.test nhờ gọi curl a.test',
  ])('không phải lệnh: %s', (text) => expect(isCurl(text)).toBe(false));
});

describe('dán lệnh cURL vào ô địa chỉ', () => {
  it('request trống thì điền tại chỗ, ⌘Z hay nút Hoàn tác đều trả lại', async () => {
    const id = show();
    await paste('curl https://a.test/đơn-hàng -X POST');
    expect(await screen.findByText('cURL command read')).toBeInTheDocument();
    expect(now(id)).toMatchObject({ method: 'POST', url: read.url, auth: null });
    expect(others(id)).toEqual([]);
    await userEvent.type(input(), '{Control>}z{/Control}');
    expect(now(id)).toMatchObject({ method: 'GET', url: '' });
  });

  it('request đã có nội dung thì mở request khác, request cũ còn nguyên', async () => {
    const id = show({ url: 'https://b.test' });
    const before = now(id);
    await paste('curl https://a.test/đơn-hàng');
    const button = await screen.findByRole('button', { name: 'Put into the open request' });
    expect(now(id)).toEqual(before);
    const [draft = ''] = others(id);
    expect(now(draft).url).toBe(read.url);
    expect(docOf(draft)?.parent).toBe('shop');
    await userEvent.click(button);
    expect(now(id)).toMatchObject({ method: 'POST', url: read.url });
    expect(docOf(draft)).toBeUndefined();
  });

  it('bấm Hoàn tác khi request đã đóng thì nói vì sao không làm được', async () => {
    const id = show();
    await paste('curl https://a.test/đơn-hàng');
    const button = await screen.findByRole('button', { name: 'Undo' });
    act(() => forgetDoc(id));
    await userEvent.click(button);
    expect(await screen.findByText(/cannot be undone|can't be undone/)).toBeInTheDocument();
  });

  it('không gửi xác thực của collection tới địa chỉ trong lệnh', async () => {
    shopAuth = { type: 'bearer', token: '{{token}}' };
    const id = show();
    await paste('curl https://a.test');
    expect(
      await screen.findByText(
        /Not using the auth of Cửa hàng because the command doesn't have any/,
      ),
    ).toBeInTheDocument();
    expect(now(id).auth).toEqual({ type: 'none' });
  });

  it('phần không chuyển được hiện trong thông báo, nhiều quá thì gộp', async () => {
    parsed.notes = Array.from({ length: 7 }, (_, index) => ({
      place: index ? 'lệnh 2' : '',
      text: `bỏ cờ số ${index}`,
    }));
    show();
    await paste('curl https://a.test');
    const words = await screen.findByText(/Skipped flag number 0/);
    expect(words).toHaveTextContent('Lệnh 2: bỏ cờ số 4');
    expect(words).not.toHaveTextContent('bỏ cờ số 5');
    expect(words).toHaveTextContent('And 2 more notes.');
  });

  it('nhiều lệnh thì mỗi lệnh một request', async () => {
    parsed.requests = ['một', 'hai', 'ba'].map((name) => blankRequest({ url: `https://${name}` }));
    const id = show({ url: 'https://b.test' });
    await paste('curl một; curl hai; curl ba');
    expect(await screen.findByText('Opened 3 requests from cURL commands')).toBeInTheDocument();
    expect(others(id).map((one) => now(one).url)).toEqual([
      'https://một',
      'https://hai',
      'https://ba',
    ]);
  });

  it('quá nhiều lệnh thì không mở gì mà nói phải làm sao', async () => {
    parsed.requests = Array.from({ length: 11 }, () => read);
    const id = show();
    await paste('curl a.test');
    expect(await screen.findByText(/11 cURL commands/)).toBeInTheDocument();
    expect(others(id)).toEqual([]);
  });

  it('không đọc được thì vẫn dán như chữ và nói vì sao', async () => {
    fakeEngine({
      'curl.parse': () => {
        throw new EngineError({
          code: 'refused',
          message: 'line 1, column 6: dấu nháy chưa đóng',
          detail: null,
        });
      },
    });
    const id = show();
    await paste("curl 'https://a.test");
    expect(await screen.findByRole('alert')).toHaveTextContent('dấu nháy chưa đóng');
    expect(now(id).url).toBe("curl 'https://a.test");
  });

  it('gõ tay chữ curl thì không đọc gì', async () => {
    const id = show();
    await userEvent.type(input(), 'curl a.test');
    expect(now(id).url).toBe('curl a.test');
    expect(engine.paramsOf('curl.parse')).toEqual([]);
  });
});

describe('gợi ý địa chỉ', () => {
  it('hiện method, địa chỉ có tô chỗ khớp, và nguồn', async () => {
    const id = show();
    await userEvent.type(input(), 'https://Sho');
    const [first, second] = await rows();
    expect(first).toHaveTextContent('POSThttps://api.shop.test/ordersCửa hàng / Đơn');
    expect(first?.querySelector('mark')).toHaveTextContent('sho');
    expect(second).toHaveTextContent('History, 2 giờ trước');
    expect(engine.paramsOf('suggest.urls').at(-1)).toEqual({ text: 'sho', limit: 8, except: id });
  });

  it('gõ dạng đã mã hóa thì không tô nhầm chỗ khác', async () => {
    show();
    await userEvent.type(input(), '%C3%A1');
    expect((await rows())[0]?.querySelector('mark')).toBeEmptyDOMElement();
  });

  it('chưa đủ hai chữ sau https:// thì không tìm', async () => {
    show();
    await userEvent.type(input(), 'https://a');
    await new Promise((done) => setTimeout(done, 100));
    expect(engine.paramsOf('suggest.urls')).toEqual([]);
  });

  it('request còn trống thì điền cả, và lấy biến ở chỗ của request được chọn', async () => {
    const id = show();
    await userEvent.type(input(), 'shop');
    await rows();
    await userEvent.keyboard('{ArrowDown}{Enter}');
    await vi.waitFor(() => expect(now(id).headers).toHaveLength(1));
    expect(engine.paramsOf('suggest.request')).toEqual([{ source: suggestions[0]?.source }]);
    expect(docOf(id)?.parent).toBe('other');
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now(id)).toMatchObject({ url: 'shop', headers: [] });
    expect(docOf(id)?.parent).toBe('shop');
  });

  it('request đã soạn thì chỉ thay method, địa chỉ và params', async () => {
    const headers = [blankField({ name: 'X-Own', value: '1' })];
    const id = show({ headers });
    await userEvent.type(input(), 'shop');
    await userEvent.click((await rows())[1] as HTMLElement);
    await vi.waitFor(() => expect(now(id).url).toBe(read.url));
    expect(now(id)).toMatchObject({ method: 'POST', headers });
    expect(docOf(id)?.parent).toBe('shop');
  });

  it('dán một địa chỉ thì không mở danh sách che phần bên dưới', async () => {
    show();
    await paste('https://shop.test/books');
    await new Promise((done) => setTimeout(done, 100));
    expect(engine.paramsOf('suggest.urls')).toEqual([]);
  });
});

describe('gửi', () => {
  it('bấm đúp vào nút Gửi chỉ gửi một lần, còn phím tắt thì gửi lại được', async () => {
    fakeEngine({
      'variables.visible': () => [],
      'variables.dynamic': () => [],
      'request.cancel': () => true,
      'request.send': () => new Promise(() => {}),
    });
    const id = show({ method: 'POST', url: 'https://a.test/đơn-hàng' });
    const button = () => screen.getByRole('button', { name: 'Send' });
    await userEvent.click(button());
    await vi.waitFor(() => expect(useSends.getState().sending[id]).toBeDefined());
    const first = useSends.getState().sending[id]?.send;
    await userEvent.click(button());
    expect(useSends.getState().sending[id]?.send).toBe(first);
    void send(id);
    await vi.waitFor(() => expect(useSends.getState().sending[id]?.send).not.toBe(first));
  });
});
