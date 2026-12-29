import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SectionTabs } from './SectionTabs';

const NAMES = ['Body', 'Headers', 'Cookies', 'Kiểm tra', 'Mạng'];

function Bar() {
  const [value, setValue] = useState('Body');
  const sections = NAMES.map((name) => ({ id: name, label: name }));
  return <SectionTabs label="Các mục" value={value} sections={sections} onChange={setValue} />;
}

const tabs = () => screen.getAllByRole('tab').map((tab) => tab.textContent);

describe('a section row without enough room', () => {
  // Each section is 50 wide, the row 200: jsdom cannot measure.
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(50);
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(200);
  });
  afterEach(() => vi.restoreAllMocks());

  it('gathers the overflow into the "…" button, and choosing there brings that section onto the row', async () => {
    const user = userEvent.setup();
    render(<Bar />);
    expect(tabs()).toEqual(['Body', 'Headers', 'Cookies']);
    await user.click(screen.getByRole('button', { name: 'More sections' }));
    const menu = await screen.findByRole('menu');
    expect(within(menu).getAllByRole('menuitem')).toHaveLength(2);
    await user.click(within(menu).getByRole('menuitem', { name: 'Mạng' }));
    expect(tabs()).toEqual(['Body', 'Headers', 'Mạng']);
    expect(screen.getByRole('tab', { name: 'Mạng' })).toHaveAttribute('aria-selected', 'true');
  });
});
