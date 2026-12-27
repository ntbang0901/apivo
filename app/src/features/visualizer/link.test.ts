import { expect, test } from 'vitest';
import { requestedLink } from './link';

const ask = (open: unknown) => requestedLink({ open });

test('only web and mail links outside the app are opened', () => {
  expect(ask('https://example.com/a?b=1')).toBe('https://example.com/a?b=1');
  expect(ask('mailto:a@example.com')).toBe('mailto:a@example.com');
  for (const bad of ['javascript:alert(1)', 'file:///etc/passwd', 's1post://x', '/a', 7]) {
    expect(ask(bad)).toBeNull();
  }
  expect(ask(`${location.origin}/blob/visualizer/x`)).toBeNull();
  expect(requestedLink(null)).toBeNull();
  expect(requestedLink('https://example.com')).toBeNull();
});
