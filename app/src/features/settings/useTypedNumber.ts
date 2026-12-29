import { useEffect, useRef, useState } from 'react';

/**
 * A typed number only takes effect once finished, for settings where a smaller number deletes data. Changing
 * 1000 to 500 passes through 5, and applying that would delete almost all history.
 */
export function useTypedNumber(saved: number, save: (value: number) => void) {
  const [typed, setTyped] = useState<number | null | undefined>();
  const done = () => {
    if (typeof typed === 'number' && typed !== saved) save(typed);
    setTyped(undefined);
  };
  const last = useRef(done);
  useEffect(() => {
    last.current = done;
  });
  // Closing the tab by shortcut removes the field before it can report losing focus.
  useEffect(() => () => last.current(), []);
  return { value: typed === undefined ? saved : typed, onChange: setTyped, onDone: done };
}
