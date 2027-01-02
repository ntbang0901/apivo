import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { enterWorkspace } from '@/engine/client';
import { blankCollection } from '@/state/blank';
import { fillTree } from '@/state/tree';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { CompareDialog } from './CompareDialog';

const empty = { collections: [], environments: [], datasets: [], mocks: [], nodes: {} };

function open() {
  enterWorkspace('first');
  fillWorld([{ id: 'shop', doc: { kind: 'collection', ...blankCollection('Shop') } }]);
  fakeEngine({ 'spec.compare': () => new Promise(() => {}) });
  const close = vi.fn();
  render(
    <>
      <CompareDialog
        collection="shop"
        source={undefined}
        from="api.yaml"
        left={undefined}
        close={close}
      />
      <ToastHost />
    </>,
  );
  return close;
}

describe('a collection that is no longer there', () => {
  afterEach(() => enterWorkspace(null));

  it('closes the differences and says it was deleted', async () => {
    const close = open();
    act(() => fillTree(empty));
    expect(close).toHaveBeenCalled();
    expect(await screen.findByText('The collection was deleted.')).toBeVisible();
  });

  it('claims no such thing when another workspace was opened', async () => {
    const close = open();
    act(() => {
      enterWorkspace('second');
      fillTree(empty);
    });
    expect(close).toHaveBeenCalled();
    await new Promise((done) => setTimeout(done, 50));
    expect(screen.queryByText('The collection was deleted.')).toBeNull();
  });
});
