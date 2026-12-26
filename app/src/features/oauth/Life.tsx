import { useEffect, useState } from 'react';
import { Badge } from '@/ui/Labels';
import { lifeOf } from './words';

/** Giờ hiện tại, cập nhật mỗi giây để các con số đếm ngược chạy đúng. */
export function useNow(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** Nhãn cho biết token còn dùng được bao lâu. */
export function Life({ expiresAt }: { expiresAt: number | null }) {
  const { text, tone } = lifeOf(expiresAt, useNow());
  return <Badge tone={tone}>{text}</Badge>;
}
