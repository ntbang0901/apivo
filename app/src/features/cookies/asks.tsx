import { askInTurn } from '@/features/parts/askInTurn';
import { CookieAsk } from './CookieAsk';

export function listenForAsks(): void {
  askInTurn('cookies', ({ run, about }, reply) => {
    if (about.type !== 'cookies') return null;
    const later = run === null ? undefined : () => reply('later');
    return <CookieAsk about={about} close={reply} later={later} />;
  });
}
