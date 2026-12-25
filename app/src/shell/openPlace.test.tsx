import { render, renderHook, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ItemContext, PlacedInput } from '@/editor/place';
import { blankEnvironment, blankRequest } from '@/state/blank';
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

  it('biết phần nào của tài liệu chưa có khung sửa', () => {
    expect(hasPlace('request', '/headers/0/value')).toBe(true);
    expect(hasPlace('request', '/url')).toBe(true);
    expect(hasPlace('request', '/examples/0/response/body')).toBe(false);
    expect(hasPlace('environment', '/variables/0/value')).toBe(true);
  });
});
