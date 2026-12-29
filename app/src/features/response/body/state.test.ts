import { renderHook } from '@testing-library/react';
import { act } from 'react';
import { expect, test } from 'vitest';
import { fakeEngine } from '../../../../tests/engine';
import { moveTo } from '../../../../tests/workspaces';
import { changeTools, useTools } from './state';

test('the filter box does not open on a same-ID request of another workspace, and is still there on return', () => {
  fakeEngine();
  moveTo('a');
  const { result } = renderHook(() => useTools('xem'));
  act(() => changeTools('xem', { filterOpen: true, draft: '$.items' }));
  act(() => moveTo('b'));
  expect(result.current).toMatchObject({ filterOpen: false, draft: '' });
  act(() => moveTo('a'));
  expect(result.current).toMatchObject({ filterOpen: true, draft: '$.items' });
});
