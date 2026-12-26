import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, vi } from 'vitest';
import type { PayloadKind } from '@/engine/api';
import { EngineError } from '@/engine/client';
import { platform } from '@/platform';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { PayloadEditor } from './PayloadEditor';
import { PayloadView } from './PayloadView';
import { viewedAs } from './payload';

it('đổi qua lại giữa chữ, hex và base64 theo byte', () => {
  expect(viewedAs('text', 'Ô 😀', 'hex')).toBe('c3 94 20 f0 9f 98 80');
  expect(viewedAs('hex', 'c3 94', 'text')).toBe('Ô');
  expect(viewedAs('hex', 'ff 00', 'base64')).toBe('/wA=');
  expect(viewedAs('base64', '/wA=', 'hex')).toBe('ff 00');
  expect(viewedAs('json', '{"a":1}', 'xml')).toBe('{"a":1}');
  const long = viewedAs('text', 'a'.repeat(17), 'hex');
  expect(long).toBe(`${'61 '.repeat(15)}61\n61`);
});

const shown = () => screen.getByRole('region', { name: 'Nội dung tin' }).textContent ?? '';

it('tin JSON hiện đã làm đẹp, đổi sang hex được, chép đúng chữ đang xem', async () => {
  fillWorld();
  const copy = vi.spyOn(platform, 'copy').mockResolvedValue();
  fakeEngine({ 'text.format': () => '{\n  "giá": 1\n}' });
  const save = vi.fn();
  render(<PayloadView kind="json" text='{"giá":1}' size={10} onSave={save} />);
  await waitFor(() => expect(shown()).toContain('  "giá": 1'));
  await userEvent.click(screen.getByRole('button', { name: 'Lưu ra file…' }));
  expect(save).toHaveBeenCalled();

  await userEvent.click(screen.getByRole('combobox', { name: 'Kiểu xem' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Hex' }));
  await waitFor(() => expect(shown()).toContain('7b 22 67 69'));
  await userEvent.click(screen.getByRole('button', { name: 'Chép nội dung' }));
  expect(copy.mock.lastCall?.[0]).toMatch(/^7b 22 67 69/);
});

it('nội dung bị cắt thì hiện nguyên chữ nhận được và xin thêm được', async () => {
  fillWorld();
  const engine = fakeEngine();
  const more = vi.fn();
  render(<PayloadView kind="json" text='{"giá":' size={4096} cut onMore={more} />);
  await userEvent.click(screen.getByRole('button', { name: 'Xem thêm' }));
  expect(more).toHaveBeenCalled();
  expect(shown()).toContain('{"giá":');
  expect(engine.paramsOf('text.format')).toEqual([]);
});

it('tin HTML chỉ hiện chữ, muốn xem trang thì vào khung không chạy được gì', async () => {
  fillWorld();
  fakeEngine();
  render(<PayloadView kind="html" text="<script>alert(1)</script><b>đậm</b>" size={35} />);
  expect(shown()).toContain('<script>alert(1)</script>');
  expect(screen.queryByTitle('Trang trong tin')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Xem trang' }));
  const page = screen.getByTitle('Trang trong tin');
  expect(page.getAttribute('sandbox')).toBe('');
});

function Composer({ start }: { start: { type: PayloadKind; text: string } }) {
  const [value, setValue] = useState(start);
  return (
    <>
      <PayloadEditor
        id="tab"
        label="Tin đang soạn"
        kinds={['text', 'json', 'hex']}
        value={value}
        onChange={setValue}
      />
      <output>{value.type}</output>
    </>
  );
}

it('JSON sai thì nói chỗ sai mà vẫn để gửi, hex sai thì chưa gửi được', async () => {
  fillWorld();
  const fail = (message: string) => {
    throw new EngineError({ code: 'refused', message, detail: null });
  };
  const engine = fakeEngine({
    'text.format': () => fail('dòng 2, cột 1: thiếu dấu đóng ngoặc'),
    'text.encode': () => fail('dòng 1: “x” không phải chữ số hệ mười sáu (0-9, a-f)'),
  });
  render(<Composer start={{ type: 'json', text: '{' }} />);
  expect(await screen.findByText(/Dòng 2, cột 1/)).toHaveTextContent('vẫn gửi nguyên');

  await userEvent.click(screen.getByRole('combobox', { name: 'Kiểu nội dung' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Hex' }));
  expect(await screen.findByText(/Chưa gửi được/)).toHaveTextContent('“x”');
  expect(engine.paramsOf('text.encode')).toContainEqual({ kind: 'hex', text: '{' });
});

it('tin nhị phân đọc được như chữ khi chọn vậy, kiểu chọn ở tin chữ thì không theo sang', async () => {
  fillWorld();
  fakeEngine();
  const choose = async (name: string) => {
    await userEvent.click(screen.getByRole('combobox', { name: 'Kiểu xem' }));
    await userEvent.click(await screen.findByRole('option', { name }));
  };
  const { rerender } = render(<PayloadView kind="hex" text="63 68 c3 a0 6f" size={5} />);
  await choose('Chữ');
  await waitFor(() => expect(shown()).toContain('chào'));
  await choose('HTML');
  await userEvent.click(screen.getByRole('button', { name: 'Xem trang' }));
  expect(screen.getByTitle('Trang trong tin')).toHaveAttribute('srcdoc', 'chào');

  rerender(<PayloadView kind="text" text="một" size={4} />);
  await choose('Chữ');
  rerender(<PayloadView kind="hex" text="ff 00" size={2} />);
  await waitFor(() => expect(shown()).toContain('ff 00'));
});
