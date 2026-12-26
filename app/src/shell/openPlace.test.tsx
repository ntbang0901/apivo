import { render, renderHook, screen } from '@testing-library/react';
import { useRef } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ItemContext, PlacedInput, useRevealText } from '@/editor/place';
import { blankEnvironment, blankField, blankRequest } from '@/state/blank';
import { editDoc } from '@/state/docs';
import { useSection } from '@/state/sections';
import { fakeEngine } from '../../tests/engine';
import { fillWorld } from '../../tests/world';
import { hasPlace, openPlace } from './openPlace';
import { register } from './registry';

register({
  id: 'test',
  requestSections: [
    { id: 'headers', title: () => 'Headers', order: 1, component: () => null, holds: ['headers'] },
  ],
});

beforeEach(() => {
  fakeEngine();
  fillWorld([
    { id: 'books', open: true, doc: { kind: 'request', ...blankRequest({ url: '/v1/books' }) } },
    { id: 'local', open: true, doc: { kind: 'environment', ...blankEnvironment('Máy tôi') } },
  ]);
});

const Field = ({ id }: { id: string }) => (
  <ItemContext value={id}>
    <PlacedInput aria-label={id} place="/headers/0/value" defaultValue="qua /v1/ rồi" />
  </ItemContext>
);

function Lines({ value }: { value: string }) {
  const input = useRef<HTMLTextAreaElement>(null);
  useRevealText('/headers/0/value', input);
  return <textarea ref={input} aria-label="nhiều dòng" defaultValue={value} />;
}

describe('mở đúng chỗ của một đoạn chữ', () => {
  it('chuyển sang đúng mục rồi bôi chọn đoạn chữ trong đúng ô', async () => {
    render(
      <>
        <Field id="other" />
        <Field id="books" />
      </>,
    );
    await openPlace('books', { pointer: '/headers/0/value', from: 5, to: 7 });
    const { result } = renderHook(() => useSection('request', 'books', 'params'));
    expect(result.current[0]).toBe('headers');
    const field = screen.getByRole<HTMLInputElement>('textbox', { name: 'books' });
    await vi.waitFor(() => expect(field).toHaveFocus());
    expect([field.selectionStart, field.selectionEnd]).toEqual([5, 7]);
  });

  it('ô hiện ra sau vẫn nhận được, và không giành con trỏ khi đang đi bằng phím', async () => {
    await openPlace('books', { pointer: '/headers/0/value', from: 5, to: 7 }, false);
    render(<Field id="books" />);
    const field = screen.getByRole<HTMLInputElement>('textbox', { name: 'books' });
    expect([field.selectionStart, field.selectionEnd]).toEqual([5, 7]);
    expect(field).not.toHaveFocus();
  });

  it('xuống dòng kiểu Windows không làm lệch đoạn được bôi chọn', async () => {
    const value = 'một\r\nhai\r\nba /v1/';
    editDoc('books', { headers: [blankField({ name: 'X', value })] });
    render(
      <ItemContext value="books">
        <Lines value={value} />
      </ItemContext>,
    );
    await openPlace('books', { pointer: '/headers/0/value', from: 13, to: 17 });
    const field = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'nhiều dòng' });
    await vi.waitFor(() => expect(field).toHaveFocus());
    expect(field.value.slice(field.selectionStart, field.selectionEnd)).toBe('/v1/');
  });

  it('biết phần nào của tài liệu chưa có khung sửa', () => {
    expect(hasPlace('request', '/headers/0/value')).toBe(true);
    expect(hasPlace('request', '/url')).toBe(true);
    expect(hasPlace('request', '/examples/0/response/body')).toBe(false);
    expect(hasPlace('environment', '/variables/0/value')).toBe(true);
  });
});
