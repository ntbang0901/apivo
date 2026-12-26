import { renderHook } from '@testing-library/react';
import { act } from 'react';
import { expect, test } from 'vitest';
import { fakeEngine } from '../../../../tests/engine';
import { moveTo } from '../../../../tests/workspaces';
import { changeTools, useTools } from './state';

test('ô lọc không mở theo ở request cùng ID của workspace khác, và còn đó khi quay lại', () => {
  fakeEngine();
  moveTo('a');
  const { result } = renderHook(() => useTools('xem'));
  act(() => changeTools('xem', { filterOpen: true, draft: '$.items' }));
  act(() => moveTo('b'));
  expect(result.current).toMatchObject({ filterOpen: false, draft: '' });
  act(() => moveTo('a'));
  expect(result.current).toMatchObject({ filterOpen: true, draft: '$.items' });
});
