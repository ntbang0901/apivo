import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { BodyDoc } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { blankBody, blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { fillMemory } from '@/state/memory';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { BodySection } from './BodySection';

function open(body: Partial<BodyDoc>, format: (text: string) => string = (text) => text) {
  const engine = fakeEngine({
    'item.lineage': () => [],
    'variables.visible': () => [],
    'variables.dynamic': () => [],
    'text.format': ({ text }) => format(text),
  });
  const doc = blankRequest({ method: 'POST', body: { ...blankBody(), ...body } });
  fillWorld([{ id: 'add', open: true, doc: { kind: 'request', ...doc } }]);
  render(
    <>
      <BodySection id="add" />
      <ToastHost />
    </>,
  );
  return engine;
}

const text = () => {
  const doc = docOf('add')?.doc;
  return doc?.kind === 'request' ? doc.body.text : null;
};

describe('BodySection', () => {
  it('làm đẹp JSON theo cách thụt dòng đã chọn trong cài đặt', async () => {
    const engine = open({ type: 'json', text: '{"a":1}' }, () => '{\n  "a": 1\n}');
    await userEvent.click(screen.getByRole('button', { name: 'Format' }));
    await vi.waitFor(() => expect(text()).toBe('{\n  "a": 1\n}'));
    expect(engine.paramsOf('text.format')).toEqual([
      { text: '{"a":1}', kind: 'json', indent: '    ' },
    ]);
  });

  it('nội dung sai cú pháp thì giữ nguyên chữ và nói sai ở đâu', async () => {
    open({ type: 'json', text: '{"a":}' }, () => {
      throw new EngineError({
        code: 'refused',
        message: 'line 1, column 6: thiếu giá trị',
        detail: null,
      });
    });
    await userEvent.click(screen.getByRole('button', { name: 'Format' }));
    expect(await screen.findByRole('alertdialog', { hidden: true })).toHaveTextContent(
      'Line 1, column 6: thiếu giá trị',
    );
    expect(text()).toBe('{"a":}');
  });

  it('JSON chép từ chat bị hỏng thì có lời nhắc và sửa hộ được bằng một nút', async () => {
    open({ type: 'json', text: '{\n  “tên”: “Bưởi”,\n}' });
    expect(await screen.findByText(/The JSON has 3 problems/)).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Go to line 2' }));
    expect(document.activeElement).toHaveClass('cm-content');
    await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
    expect(text()).toBe('{\n  "tên": "Bưởi"\n}');
    await vi.waitFor(() => expect(screen.queryByText(/The JSON has/)).toBeNull());
  });

  it('chỉ có một chỗ hỏng thì nói đúng đó là gì', async () => {
    open({ type: 'json', text: '{\n  "a": 1,\n}' });
    expect(await screen.findByText(/^Line 2: Extra comma/)).toBeVisible();
  });

  it('không mời làm đẹp thứ chưa làm đẹp được', () => {
    open({ type: 'text', text: 'chào' });
    expect(screen.queryByRole('button', { name: 'Format' })).not.toBeInTheDocument();
  });
});

describe('kiểu body', () => {
  const kind = () => {
    const doc = docOf('add')?.doc;
    return doc?.kind === 'request' ? doc.body.type : null;
  };

  it('chọn raw thì ra JSON lần đầu, rồi nhớ ngôn ngữ vừa dùng', async () => {
    const user = userEvent.setup();
    open({ type: 'none' });
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('json');
    await user.click(screen.getByRole('combobox', { name: 'Raw language' }));
    await user.click(await screen.findByRole('option', { name: 'XML' }));
    expect(kind()).toBe('xml');
    await user.click(screen.getByRole('radio', { name: 'form-data' }));
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('xml');
  });

  it('body XML đọc từ file, sang none rồi quay lại raw thì vẫn là XML', async () => {
    fillMemory({ app: {}, workspace: {} });
    const user = userEvent.setup();
    open({ type: 'xml', text: '<a/>' });
    await user.click(screen.getByRole('radio', { name: 'none' }));
    await user.click(screen.getByRole('radio', { name: 'raw' }));
    expect(kind()).toBe('xml');
  });

  it('đổi ngôn ngữ raw thì Content-Type gõ tay theo kiểu cũ đổi theo, kiểu riêng thì giữ', async () => {
    const user = userEvent.setup();
    open({ type: 'json', text: '<a/>' });
    const row = (name: string, value: string) => ({ name, value, description: '', enabled: true });
    act(() =>
      editDoc<'request'>('add', {
        headers: [
          row('content-type', 'application/json'),
          row('Content-Type', 'application/vnd+json'),
        ],
      }),
    );
    await user.click(screen.getByRole('combobox', { name: 'Raw language' }));
    await user.click(await screen.findByRole('option', { name: 'XML' }));
    const doc = docOf('add')?.doc;
    expect(doc?.kind === 'request' && doc.headers.map((header) => header.value)).toEqual([
      'application/xml',
      'application/vnd+json',
    ]);
  });

  it('đi bằng mũi tên qua các kiểu', async () => {
    const user = userEvent.setup();
    open({ type: 'none' });
    screen.getByRole('radio', { name: 'none' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(kind()).toBe('multipart');
    expect(screen.getByRole('radio', { name: 'form-data' })).toHaveFocus();
  });

  it('JSON trống thì nút làm đẹp mờ chứ không biến mất', () => {
    open({ type: 'json', text: '' });
    expect(screen.getByRole('button', { name: 'Format' })).toBeDisabled();
  });
});

describe('báo sai JSON', () => {
  it('thiếu dấu phẩy thì nói dòng nào, sai gì, và sửa hộ được', async () => {
    open({ type: 'json', text: '{\n  "a": 1\n  "b": 2\n}' });
    expect(await screen.findByText('Line 2: A comma is missing')).toBeVisible();
    await userEvent.click(screen.getByRole('button', { name: 'Fix it' }));
    expect(text()).toBe('{\n  "a": 1,\n  "b": 2\n}');
    await vi.waitFor(() => expect(screen.queryByText(/Line 2:/)).toBeNull());
  });

  it('JSON đúng có biến đứng trần và ghi chú thì không báo gì', async () => {
    open({ type: 'json', text: '{\n  // giá\n  "price": {{price}}\n}' });
    await new Promise((done) => setTimeout(done, 600));
    expect(screen.queryByRole('button', { name: 'Go to line 2' })).toBeNull();
  });
});

describe('khối JSON nằm trong ô tên', () => {
  const json = '{\n  "id": {{id}},\n  "tên": "Bưởi 🍊"\n}';
  const row = (name: string, value = '') => ({ name, value, description: '', enabled: true });
  const now = () => {
    const doc = docOf('add')?.doc;
    return doc?.kind === 'request' ? doc : null;
  };
  const offer = () => screen.queryByRole('button', { name: 'Switch to raw JSON' });

  it('chuyển sang raw giữ nguyên từng ký tự, hoàn tác trả lại kiểu và bảng', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(screen.getByRole('button', { name: 'Switch to raw JSON' }));
    expect(now()?.body).toMatchObject({ type: 'json', text: json, form: [] });
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now()?.body).toMatchObject({ type: 'form', form: [row(json)] });
  });

  it('hoàn tác sau khi đã sửa chữ raw thì chữ đã sửa và header thêm sau vẫn còn', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(screen.getByRole('button', { name: 'Switch to raw JSON' }));
    act(() =>
      editDoc<'request'>('add', (doc) => ({
        body: { ...doc.body, text: '{"sửa": 1}' },
        headers: [...doc.headers, row('X-Sau', '1')],
      })),
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(now()?.body).toMatchObject({ type: 'form', form: [row(json)], text: '{"sửa": 1}' });
    expect(now()?.headers).toMatchObject([row('X-Sau', '1')]);
  });

  it.each([
    ['thiếu ngoặc', [row('{"a": 1')]],
    ['hai dòng', [row(json), row('b', '2')]],
    ['có giá trị', [row(json, 'x')]],
  ])('không mời khi %s', (_, form) => {
    open({ type: 'form', form });
    expect(offer()).toBeNull();
  });

  it('bấm × thì không nhắc lại', async () => {
    open({ type: 'form', form: [row(json)] });
    await userEvent.click(
      screen.getByRole('button', { name: "Don't suggest this for this request" }),
    );
    expect(offer()).toBeNull();
  });
});
