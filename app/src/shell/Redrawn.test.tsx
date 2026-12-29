import { act, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { setLanguage, t } from '@/i18n';
import { Redrawn } from './Redrawn';

afterEach(() => act(() => setLanguage('en')));

const page = (language: 'vi' | 'en') => {
  setLanguage(language);
  return (
    <Redrawn by={language}>
      <div data-testid="list" />
      {language === 'vi' && <span>changed</span>}
      <button type="button">{t('Save')}</button>
      <button type="button">{t('Cancel')}</button>
    </Redrawn>
  );
};

it('a new language keeps the focus and the scroll position', () => {
  const { rerender } = render(page('en'));
  const list = screen.getByTestId('list');
  list.scrollTop = 120;
  screen.getByRole('button', { name: 'Cancel' }).focus();

  rerender(page('vi'));

  expect(screen.getByTestId('list')).not.toBe(list);
  expect(screen.getByTestId('list').scrollTop).toBe(120);
  expect(screen.getByRole('button', { name: 'Hủy' })).toHaveFocus();
});

it('nobody gets the focus when nothing had it', () => {
  const { rerender } = render(page('en'));
  rerender(page('vi'));
  expect(document.body).toHaveFocus();
});
