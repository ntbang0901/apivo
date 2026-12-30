import type { MovedServer } from '@/engine/api';
import { t } from '@/i18n';
import { Banner } from '@/ui/Notice';

/** Before signing in at a place that claims to be a server this machine knows from elsewhere. */
export function MovedNotice({ moved }: { moved: MovedServer }) {
  return (
    <Banner kind="warn">
      {t(
        'This server identifies itself as the one you added at {from}, but its address or certificate has changed. Sign in only if the server owner told you about this change.',
        { from: moved.from },
      )}
      {moved.workspaces.length > 0 && (
        <> {t('{names} will sync with this server.', { names: moved.workspaces.join(', ') })}</>
      )}
    </Banner>
  );
}
