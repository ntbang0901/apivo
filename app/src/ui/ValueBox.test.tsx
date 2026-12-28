import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import { ValueBox } from './ValueBox';

function Held({ start = '', masked = true }: { start?: string; masked?: boolean }) {
  const [value, setValue] = useState(start);
  return (
    <>
      <ValueBox aria-label="value" masked={masked} value={value} onValue={setValue} />
      <output>{JSON.stringify(value)}</output>
    </>
  );
}

const box = () => screen.getByLabelText('value');
const paste = (text: string) => fireEvent.paste(box(), { clipboardData: { getData: () => text } });

it('a one-line secret sits in a real password field, masked by the system and screen readers', async () => {
  render(<Held />);
  await userEvent.type(box(), 'token');
  expect(box()).toHaveAttribute('type', 'password');
  expect(screen.getByRole('status')).toHaveTextContent('"token"');
});

it('pasting a multiline key keeps every line, stays masked and keeps the cursor in the box', async () => {
  render(<Held start="ab" />);
  await userEvent.click(box());
  paste('line one\r\nline two\n');
  expect(screen.getByRole('status')).toHaveTextContent('"abline one\\nline two\\n"');
  expect(box().tagName).toBe('TEXTAREA');
  expect(box()).toHaveAttribute('data-masked', 'true');
  expect(box()).toHaveFocus();
});

it('pasting a token with a trailing newline stays a password field', () => {
  render(<Held />);
  const wasNotTaken = paste('token\n');
  expect(wasNotTaken).toBe(true);
  expect(box()).toHaveAttribute('type', 'password');
});

it('a masked multiline value cannot be copied out', () => {
  render(<Held start={'one\ntwo'} />);
  expect(fireEvent.copy(box())).toBe(false);
  expect(fireEvent.cut(box())).toBe(false);
});

it('a value that is not masked copies as usual', () => {
  render(<Held start={'one\ntwo'} masked={false} />);
  expect(fireEvent.copy(box())).toBe(true);
});

it('a field that focuses and selects itself keeps a pasted key through further typing', async () => {
  function Opened() {
    const [value, setValue] = useState('');
    return (
      <>
        <ValueBox
          aria-label="value"
          autoFocus
          masked
          value={value}
          onValue={setValue}
          onFocus={({ target }) => target.select()}
        />
        <output>{JSON.stringify(value)}</output>
      </>
    );
  }
  render(<Opened />);
  paste('one\ntwo');
  await userEvent.keyboard('!');
  expect(screen.getByRole('status')).toHaveTextContent('"one\\ntwo!"');
});

it('⇧Enter adds a line to a one-line secret, which stays masked', async () => {
  render(<Held start="ab" />);
  await userEvent.click(box());
  await userEvent.keyboard('{Shift>}{Enter}{/Shift}cd');
  expect(screen.getByRole('status')).toHaveTextContent('"ab\\ncd"');
  expect(box().tagName).toBe('TEXTAREA');
  expect(box()).toHaveAttribute('data-masked', 'true');
  expect(box()).toHaveFocus();
});

it('showing a key from a button beside a self-focusing box leaves the keyboard on the button', async () => {
  function Opened() {
    const [shown, setShown] = useState(false);
    return (
      <>
        <ValueBox
          aria-label="value"
          autoFocus
          masked={!shown}
          value={shown ? 'one\ntwo' : ''}
          onValue={() => {}}
        />
        <button type="button" onClick={() => setShown(true)}>
          Show
        </button>
      </>
    );
  }
  render(<Opened />);
  expect(box()).toHaveFocus();
  await userEvent.tab();
  await userEvent.keyboard(' ');
  expect(box().tagName).toBe('TEXTAREA');
  expect(screen.getByRole('button', { name: 'Show' })).toHaveFocus();
});
