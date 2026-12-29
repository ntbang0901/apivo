import { expect, test } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { NO_FILTER } from './filter';
import { select, setFilter, useTreeView } from './view';

test('switching workspaces clears the selection and filter of the previous one', () => {
  fakeEngine();
  moveTo('a');
  select(['mot', 'hai']);
  setFilter({ query: 'don hang' });
  useTreeView.setState({ renaming: 'hai' });
  moveTo('b');
  expect(useTreeView.getState()).toEqual({
    selected: [],
    cursor: null,
    anchor: null,
    renaming: null,
    filter: NO_FILTER,
  });
});
