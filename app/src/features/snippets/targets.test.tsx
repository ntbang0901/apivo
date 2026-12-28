import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { SnippetView } from './SnippetView';

// Danh sách ngôn ngữ chỉ hỏi một lần cho cả app, nên test này phải nằm riêng một file.
it('chưa lấy được danh sách ngôn ngữ thì nói vì sao và thử lại được, không để khung trống', async () => {
  fillWorld();
  let answer: () => Promise<never[]> = () => new Promise(() => {});
  const curl = { id: 'curl', language: 'Shell', library: 'cURL', highlight: 'shell', options: [] };
  fakeEngine({
    'snippet.targets': () => answer(),
    'snippet.create': () => ({ code: 'curl a', notes: [], blank: false }),
  });
  const request = { doc: blankRequest({ name: 'Thử', url: 'a' }) };
  const { unmount } = render(<SnippetView request={request} />);
  expect(screen.queryByText('Writing the code…')).toBeNull();
  expect(await screen.findByText('Writing the code…')).toBeVisible();
  unmount();

  answer = () => Promise.reject(new Error('mất kết nối'));
  render(<SnippetView request={request} />);
  expect(await screen.findByText('Mất kết nối')).toBeVisible();
  answer = async () => [curl] as never[];
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await waitFor(() =>
    expect(screen.getByRole('textbox', { name: 'Code for the request' })).toHaveTextContent(
      'curl a',
    ),
  );
});
