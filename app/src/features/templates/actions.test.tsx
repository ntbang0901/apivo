import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { blankCollection } from '@/state/blank';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { createFrom } from './actions';

beforeEach(() => {
  document.documentElement.lang = 'en';
  fillWorld();
});

describe('tạo collection từ mẫu', () => {
  it('nói file định nghĩa nào workspace giữ bản của mình', async () => {
    fakeEngine({
      'template.use': () => ({ id: 'c1', kept: ['proto/shop.proto'] }),
      'item.tree': () => ({
        id: 'c1',
        doc: { kind: 'collection', ...blankCollection('Từ mẫu') },
        children: [],
      }),
    });
    render(<ToastHost />);
    await createFrom('mau', 'Từ mẫu', {});
    expect(
      await screen.findByText(
        /The destination already has proto\/shop\.proto with different content/,
      ),
    ).toBeVisible();
  });
});
