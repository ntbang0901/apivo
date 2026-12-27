import { expect, it, vi } from 'vitest';
import { showSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport } from '../../../../tests/report';
import { kindAhead, readBodyAhead, readingOf } from './reading';

// jsdom không có Worker để làm đẹp.
vi.mock('./beautify', () => ({ beautify: async () => '<p />' }));

const tools = { filter: null, language: null, draft: '' } as never;

it('lựa chọn không hợp với loại nội dung mới thì về cách xem mặc định của nó', () => {
  const reading = (mode: 'pretty' | 'raw' | 'hex', detected: 'json' | 'text') =>
    readingOf({ look: { mode }, tools, detected, hasPreview: false }).mode;
  expect(reading('raw', 'json')).toBe('raw');
  expect(reading('hex', 'text')).toBe('hex');
  expect(reading('pretty', 'text')).toBe('raw');
});

it('chỉ đọc trước khi mục Body đang mở', async () => {
  const { calls } = fakeEngine({
    'response.view': () =>
      ({ kind: 'json', parts: 1, length: 2, lines: 1, hasPaths: true }) as never,
    'response.part': () => '{}',
  });
  useSettings.setState({
    editor: { indent: 2, useTabs: false } as never,
    response: { jsonFirst: false } as never,
  });
  const report = sendReport();
  expect(report.response?.size).toBeGreaterThan(0);
  showSection('response', 'a', 'headers');
  await readBodyAhead('a', report);
  expect(calls).toEqual([]);
  showSection('response', 'a', 'body');
  await readBodyAhead('a', report);
  expect(calls.map(({ method }) => method)).toContain('response.view');
});

it('header nói sai loại thì lần vẽ đầu đã dùng loại đọc được từ chính body', async () => {
  const { calls } = fakeEngine({
    'response.view': () =>
      ({ kind: 'html', detected: 'html', parts: 1, length: 4, lines: 1, hasPaths: false }) as never,
    'response.part': () => '<p/>',
  });
  useSettings.setState({
    editor: { indent: 2, useTabs: false } as never,
    response: { jsonFirst: false } as never,
  });
  const report = sendReport({ id: 'khác' });
  expect(report.response?.language).not.toBe('html');
  await readBodyAhead('a', report);
  expect(kindAhead(report.id)).toBe('html');
  expect(calls.length).toBeGreaterThan(0);
});
