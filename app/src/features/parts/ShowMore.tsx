import { useState } from 'react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';

/** The start of a list that may be thousands of rows long: drawing it all at once freezes the app. */
export function useFirst<T>(all: T[], page: number) {
  const [shown, setShown] = useState(page);
  return {
    first: all.slice(0, shown),
    left: Math.max(0, all.length - shown),
    showMore: () => setShown((count) => count + page),
  };
}

export function ShowMore({ left, onClick }: { left: number; onClick: () => void }) {
  if (!left) return null;
  return (
    <Button variant="ghost" size="sm" onClick={onClick}>
      {t('Show {count} more', { count: left })}
    </Button>
  );
}
