import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { register } from '@/shell/registry';
import { showReport, showReportOf } from '@/state/send';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport } from '../../../../tests/report';
import { ResponsePane } from '../ResponsePane';
import { BodySection } from './BodySection';

register({
  id: 'thử',
  responseSections: [
    { id: 'body', order: 10, title: () => 'Body', component: BodySection },
    { id: 'vẽ', order: 15, title: () => 'Trang vẽ', under: 'body', component: () => 'trang đã vẽ' },
  ],
});

const blank = () => {
  const report = sendReport();
  return { ...report, response: report.response && { ...report.response, size: 0 } };
};

test('response không có body vẫn mở được trang do script dựng', async () => {
  showReport('a', blank());
  render(<ResponsePane id="a" />);
  expect(screen.getByText('Response không có body')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Trang vẽ' }));
  expect(screen.getByText('trang đã vẽ')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Body' }));
  expect(screen.getByText('Response không có body')).toBeVisible();
});

test('trong kết quả chạy collection, trang đó là một mục riêng nên không có nút chẳng làm gì', () => {
  fakeEngine({});
  showReportOf('run 1', 'a', blank());
  render(<BodySection id="run 1" />);
  expect(screen.getByText('Response không có body')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Trang vẽ' })).toBeNull();
});
