import { KeyRound, List, LogIn } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { AuthDoc, Compose, TokenView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { isFromProfile } from '@/features/parts/oauth/aws';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { needsPerson } from './compose';
import { Life } from './Life';
import { logIn } from './login';
import { cancelLogin } from './logins';
import { RefreshToken } from './RefreshToken';
import { useTokenStatus } from './status';
import styles from './TokenCard.module.css';
import { openTokens } from './tokens/open';
import { lifeOf, titleOf } from './words';

interface Props {
  auth: AuthDoc;
  request: Compose;
  /** A new token just arrived. */
  onToken?: () => void;
}

/** The token in use for this method, and a button to get a new one. */
export function TokenCard({ auth, request, onToken }: Props) {
  const { status, problem } = useTokenStatus(request);
  const [login, setLogin] = useState<string | null>(null);
  /** The old method's error no longer applies once the user edits the fields. */
  const asked = JSON.stringify(auth);
  const [failure, setFailure] = useState<{ asked: string; reason: string } | null>(null);
  // In a narrow pane the card sits among the fields, and a reason added below easily falls out of sight.
  const card = useRef<HTMLElement>(null);
  useEffect(() => {
    if (failure) card.current?.scrollIntoView({ block: 'nearest' });
  }, [failure]);
  const isPersonal = needsPerson(auth);
  const start = async () => {
    const id = crypto.randomUUID();
    setLogin(id);
    setFailure(null);
    const { state, error } = await logIn(request, id);
    setLogin(null);
    if (state === 'failed') setFailure({ asked, reason: error ?? t('Unknown reason') });
    if (state !== 'done') return;
    onToken?.();
    toast(words.done(), { kind: 'ok' });
  };
  const profile = status?.profile ?? null;
  const own = status?.tokens.find(({ active }) => active) ?? null;
  // The app's session is beyond repair, so sending uses the AWS CLI session.
  const token = profile?.cliUntil && own && isDead(own) ? null : own;
  const words = isFromProfile(auth) ? LOGIN : GET;
  const blocked = problem ?? status?.problem ?? null;
  const missing = status?.missing ?? [];
  const why = missing.length
    ? t('{names} has no value. Check the active environment.', {
        names: missing.map((name) => `{{${name}}}`).join(', '),
      })
    : blocked && sentence(blocked);
  const canStart = status !== null && !why;
  if (profile && !profile.needsLogin && !why) return <WrittenKeys />;
  return (
    <section ref={card} aria-label={t('Token')} className={styles.card}>
      <div className={styles.line}>
        <KeyRound size={16} aria-hidden className={styles.icon} />
        {token ? (
          <InUse token={token} />
        ) : profile?.cliUntil && !why ? (
          <>
            <span className={styles.name}>{t('AWS CLI session')}</span>
            <Life expiresAt={profile.cliUntil} />
          </>
        ) : (
          <span className={styles.none}>
            {why ??
              (isPersonal ? words.none() : t('No token yet. The app gets one on the first send.'))}
          </span>
        )}
        <div className={styles.actions}>
          {token?.canRefresh && !login && (
            <RefreshToken id={token.id} onStart={() => setFailure(null)} />
          )}
          {/* Signing in does not help an unusable profile. */}
          {!(why && isFromProfile(auth)) && (
            <Button
              size="sm"
              icon={LogIn}
              variant={token || profile?.cliUntil ? 'default' : 'primary'}
              busy={login !== null}
              disabled={!canStart}
              onClick={() => void start()}
            >
              {login ? words.busy() : token ? words.again() : words.start()}
            </Button>
          )}
          {login && !isPersonal && (
            <Button
              size="sm"
              onClick={() =>
                void cancelLogin(login).catch((error) => toastError(t("Couldn't cancel"), error))
              }
            >
              {t('Cancel')}
            </Button>
          )}
          {status && status.tokens.length > 0 && <Others tokens={status.tokens} />}
        </div>
      </div>
      {token && why && <p className={styles.why}>{why}</p>}
      {failure?.asked === asked && (
        <Banner kind="error">
          <span className="selectable">{sentence(failure.reason)}</span>
        </Banner>
      )}
    </section>
  );
}

const isDead = ({ canRefresh, expiresAt }: TokenView): boolean =>
  !canRefresh && expiresAt !== null && expiresAt <= Date.now();

const GET = {
  none: () => t('No token yet.'),
  start: () => t('Get token'),
  busy: () => t('Getting token'),
  again: () => t('Get new token'),
  done: () => t('Token received'),
};
/** For AWS what is fetched is a sign-in session; keys are exchanged from it as needed. */
const LOGIN = {
  none: () => t('Not signed in to AWS.'),
  start: () => t('Sign in to AWS'),
  busy: () => t('Signing in'),
  again: () => t('Sign in again'),
  done: () => t('Signed in to AWS'),
};

function WrittenKeys() {
  return (
    <section aria-label={t('AWS keys')} className={styles.card}>
      <div className={styles.line}>
        <KeyRound size={16} aria-hidden className={styles.icon} />
        <span className={styles.none}>
          {t('This profile has its own keys, so no sign-in is needed.')}
        </span>
      </div>
    </section>
  );
}

function InUse({ token }: { token: TokenView }) {
  return (
    <>
      <span className={styles.name} title={token.scope ?? undefined}>
        {titleOf(token)}
      </span>
      <Life expiresAt={token.expiresAt} />
    </>
  );
}

/** Pick another token of the same method, or open the full list. */
function Others({ tokens }: { tokens: TokenView[] }) {
  const active = tokens.find((token) => token.active);
  if (tokens.length === 1) {
    return (
      <Button size="sm" onClick={() => openTokens(tokens[0]?.id)}>
        {t('Details')}
      </Button>
    );
  }
  return (
    <Menu
      align="end"
      items={() => [
        { heading: t('Use token') },
        ...tokens.map((token) => ({
          label: titleOf(token),
          hint: lifeOf(token.expiresAt, Date.now()).text,
          checked: token.active,
          onSelect: () =>
            void attempt(t("Couldn't switch tokens"), () => call('token.use', { id: token.id })),
        })),
        '-',
        {
          label: t('View and manage tokens'),
          icon: List,
          onSelect: () => openTokens(active?.id),
        },
      ]}
    >
      <Button size="sm">{t('Other tokens')}</Button>
    </Menu>
  );
}
