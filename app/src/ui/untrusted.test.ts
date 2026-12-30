import { expect, test } from 'vitest';
import { untrusted } from './untrusted';
import { visible } from './visible';

const read = (html: string) => {
  const box = document.createElement('div');
  box.innerHTML = untrusted(html, visible);
  return box;
};

test('a picture becomes a line with its address and nothing else is embedded', () => {
  const box = read(
    '<p><img src="https://la.example/p?q=1"><iframe src="x"></iframe><svg></svg></p>',
  );
  expect(box.querySelector('img, iframe, svg')).toBeNull();
  expect(box.textContent).toBe('[img: https://la.example/p?q=1][iframe: x]');
});

test('a link whose words hide where it goes shows the address', () => {
  const box = read('<a href="https://la.example/a">docs.example.com</a>');
  expect(box.textContent).toBe('docs.example.com (https://la.example/a)');
  expect(read('<a href="https://shop.vn">shop.vn</a>').textContent).toBe('shop.vn');
});

test('only web addresses can be opened', () => {
  const box = read('<a href="javascript:alert(1)">click</a>');
  expect(box.querySelector('a')?.hasAttribute('href')).toBe(false);
  expect(box.textContent).toBe('click (javascript:alert(1))');
});

test('no attribute fetches or dresses anything up', () => {
  const box = read(
    '<table background="https://la.example/t"><tr><td colspan="2" background="//la.example/d" class="x">a</td></tr></table><a href="https://shop.vn" ping="https://la.example/p" title="bank.vn">shop.vn</a><q cite="https://la.example/q">b</q>',
  );
  const left = [...box.querySelectorAll('*')].flatMap((one) => one.getAttributeNames());
  expect(left).toEqual(['colspan', 'href']);
});
