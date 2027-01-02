import { fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { flushSync } from 'react-dom';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { keepTyped } from './keepTyped';

let drawAgain = () => {};

function Held({ many = false }: { many?: boolean }) {
  const [value, setValue] = useState('');
  const [round, setRound] = useState(0);
  drawAgain = () => flushSync(() => setRound((now) => now + 1));
  const box = {
    'aria-label': 'value',
    title: String(round),
    value,
    onChange: (event: { target: { value: string } }) => setValue(event.target.value),
  };
  return (
    <>
      {many ? <textarea {...box} /> : <input {...box} />}
      <output>{value}</output>
    </>
  );
}

/** An earlier answer arrives while the event is still on its way down to the box. */
const interrupt = () => drawAgain();

beforeAll(keepTyped);
afterEach(() => document.removeEventListener('input', interrupt, true));

it.each([false, true])('keeps what was typed when the box is drawn again meanwhile', (many) => {
  render(<Held many={many} />);
  document.addEventListener('input', interrupt, true);
  const box = screen.getByLabelText<HTMLInputElement>('value');
  fireEvent.input(box, { target: { value: '81' } });
  expect(screen.getByRole('status')).toHaveTextContent('81');
  expect(box).toHaveValue('81');
  expect(box.selectionStart).toBe(2);
  fireEvent.input(box, { target: { value: '' } });
  expect(screen.getByRole('status')).toBeEmptyDOMElement();
});
