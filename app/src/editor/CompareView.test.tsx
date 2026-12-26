import { render, screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { fillWorld } from '../../tests/world';
import { CompareView } from './CompareView';

it('đoạn dài giống nhau được gập lại và nói bằng tiếng của app', () => {
  fillWorld();
  const same = Array.from({ length: 30 }, (_, index) => `k${index}: 1`).join('\n');
  render(
    <CompareView
      left={{ title: 'Bản của tôi', text: `${same}\nurl: a` }}
      right={{ title: 'Bản trong file', text: `${same}\nurl: b` }}
    />,
  );
  expect(screen.getAllByText('27 dòng giống nhau')).toHaveLength(2);
});
