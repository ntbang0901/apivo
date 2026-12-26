import { afterEach, expect, it, vi } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { enterWorkspace } from '@/engine/client';
import { blankRequest } from '@/state/blank';
import { useSends } from '@/state/send';
import * as toasts from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { exampleOf } from '../../../tests/examples';
import { reportOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { saveAsExample } from './save';

afterEach(() => enterWorkspace(null));

it('sang workspace khác khi chưa lưu xong thì nói là chưa lưu, và không ghi gì vào workspace mới', async () => {
  enterWorkspace('một');
  const told = vi.spyOn(toasts, 'toastError');
  const engine = fakeEngine({
    'example.make': () => {
      enterWorkspace('hai');
      return { example: exampleOf('a'), masked: 0, bodyDropped: false, large: null };
    },
  });
  fillWorld([{ id: 'r', open: true, doc: { kind: 'request', ...blankRequest() } }]);
  const response = { status: 200, reason: 'OK' } as ResponseView;
  useSends.setState({ reports: { r: { ...reportOf('lần này', null), response } } });
  await saveAsExample('r');
  expect(told).toHaveBeenCalledTimes(1);
  expect(engine.paramsOf('item.save')).toEqual([]);
});
