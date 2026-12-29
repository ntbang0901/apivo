import { useEffect, useState } from 'react';
import { Badge } from '@/ui/Labels';
import { lifeOf } from './words';

/** The current time, updated every second so countdowns run. */
export function useNow(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** A label saying how long the token stays usable. */
export function Life({ expiresAt }: { expiresAt: number | null }) {
  const { text, tone } = lifeOf(expiresAt, useNow());
  return <Badge tone={tone}>{text}</Badge>;
}
