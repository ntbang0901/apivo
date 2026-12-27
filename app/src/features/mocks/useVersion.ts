import { useEffect, useState } from 'react';
import type { AppEvent } from '@/engine/api';
import { onEngine } from '@/state/events';

/** Số đổi mỗi khi phần ruột báo một trong những tin này, để biết khi nào phải đọc lại. */
export function useVersion(...kinds: AppEvent['type'][]): number {
  const [version, setVersion] = useState(0);
  const key = kinds.join(' ');
  useEffect(() => {
    const stops = key
      .split(' ')
      .map((kind) => onEngine(kind as AppEvent['type'], () => setVersion((old) => old + 1)));
    return () => stops.forEach((stop) => void stop());
  }, [key]);
  return version;
}
