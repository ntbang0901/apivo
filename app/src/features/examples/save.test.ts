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

it('switching workspaces before saving finishes says it was not saved, and writes nothing into the new workspace', async () => {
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
