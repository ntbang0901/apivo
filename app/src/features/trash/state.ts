import { useEffect, useState } from 'react';
import type { TrashItem } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

interface Trash {
  /** Mới xóa đứng đầu. `null` khi chưa đọc xong lần đầu. */
  items: TrashItem[] | null;
  problem: string | null;
}

/** Thùng rác của mọi workspace, luôn khớp với máy dù cửa sổ nào vừa đổi nó. */
export function useTrash(): Trash & { reload: () => void } {
  const [trash, setTrash] = useState<Trash>({ items: null, problem: null });
  const [turn, setTurn] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `turn` đổi nghĩa là phải đọc lại
  useEffect(() => {
    let isStale = false;
    call('trash.list').then(
      (items) => !isStale && setTrash({ items, problem: null }),
      (error) => !isStale && setTrash({ items: null, problem: errorMessage(error) }),
    );
    return () => {
      isStale = true;
    };
  }, [turn]);
  useEffect(() => {
    const reload = () => setTurn((turn) => turn + 1);
    // Đổi số ngày giữ trong Cài đặt thì ngày xóa hẳn của mọi thứ đổi theo.
    const stops = [
      onEngine('trashChanged', reload),
      onEngine('settingsChanged', reload),
      onEngine('resync', reload),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);
  return { ...trash, reload: () => setTurn(turn + 1) };
}
