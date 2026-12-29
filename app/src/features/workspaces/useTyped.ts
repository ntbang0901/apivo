import { useState } from 'react';
import { writeLater } from '@/state/later';
import { toastError } from '@/ui/toast';

const DELAY = 500;

interface Options {
  /** Different per workspace and per field. */
  key: string;
  saved: string;
  /** The message when writing fails. */
  problem: string;
  /** Returns the text written, which may differ from what was typed since surrounding spaces are removed. */
  save: (text: string) => Promise<string>;
  isValid?: (text: string) => boolean;
}

/** The text being typed, written when the user pauses. Unusable text stays in the field. */
export function useTyped({ key, saved, problem, save, isValid = () => true }: Options) {
  const [typed, setTyped] = useState<string | null>(null);
  const change = (text: string) => {
    setTyped(text);
    writeLater(key, DELAY, async () => {
      if (!isValid(text)) return;
      try {
        const stored = await save(text);
        setTyped((now) => (now === stored ? null : now));
      } catch (error) {
        toastError(problem, error);
        throw error;
      }
    });
  };
  return [typed ?? saved, change] as const;
}
