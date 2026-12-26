import { useState } from 'react';
import { writeLater } from '@/state/later';
import { toastError } from '@/ui/toast';

const DELAY = 500;

interface Options {
  /** Khác nhau với mỗi workspace và mỗi ô. */
  key: string;
  saved: string;
  /** Câu báo khi không ghi được. */
  problem: string;
  /** Trả về chữ đã ghi, có thể khác chữ vừa gõ vì khoảng trắng ở hai đầu bị bỏ. */
  save: (text: string) => Promise<string>;
  isValid?: (text: string) => boolean;
}

/** Chữ đang gõ, tự ghi khi người dùng ngừng tay. Chữ chưa dùng được thì nằm lại trong ô. */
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
