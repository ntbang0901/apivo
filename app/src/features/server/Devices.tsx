import type { SessionInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { act } from './confirm';
import { Answer, Badge, Heading } from './Parts';
import { Row, Rows, useRowWork } from './Rows';
import { useRemote } from './remote';
import styles from './server.module.css';
import { agoOr, dateOf } from './words';

const clientName = (session: SessionInfo) =>
  session.client === 'cli' ? t('Command line') : session.client === 'web' ? t('Browser') : t('App');

const nameOf = (session: SessionInfo) => session.name || t('Unnamed device');

function SignOut({ end }: { end: () => Promise<void> }) {
  const run = useRowWork();
  return (
    <Button size="sm" onClick={() => run(end)}>
      {t('Sign out')}
    </Button>
  );
}

export function Devices({ server }: { server: string }) {
  const sessions = useRemote(`${server}/sessions`, () => call('remote.sessions', { server }));
  const end = async (session: SessionInfo) => {
    const done = await act(server, t("Couldn't sign that device out"), () =>
      call('remote.endSession', { server, session: session.id }),
    );
    if (done) toast(t('Signed out {name}', { name: nameOf(session) }), { kind: 'ok' });
    await sessions.reload();
  };
  const endOthers = async () => {
    const agreed = await confirm({
      title: t('Sign out all other devices?'),
      message: t('Each of them has to sign in again. API keys keep working.'),
      confirmLabel: t('Sign out others'),
      danger: true,
    });
    if (!agreed) return;
    const done = await act(server, t("Couldn't sign the other devices out"), () =>
      call('remote.endOtherSessions', { server }),
    );
    if (done) {
      const count = done.value.revoked;
      toast(t('Signed out {count} {count:device|devices}', { count }), { kind: 'ok' });
    }
    void sessions.reload();
  };
  const others = sessions.data?.some((session) => !session.current) ?? false;
  return (
    <>
      <Heading title={t('Devices')}>
        <Button size="sm" disabled={!others} onClick={() => void endOthers()}>
          {t('Sign out all other devices…')}
        </Button>
      </Heading>
      <p className={styles.dim}>
        {t('Where your account is signed in. Lost a laptop? Sign it out here.')}
      </p>
      <Answer from={sessions}>
        {(list) => (
          <Rows
            items={list}
            head={
              <>
                <th>{t('Device')}</th>
                <th>{t('Signed in')}</th>
                <th>{t('Last used')}</th>
                <th aria-label={t('Actions')} />
              </>
            }
          >
            {(session, place) => (
              <Row key={session.id} name={nameOf(session)} place={place}>
                <td>
                  <div className={styles.who}>
                    <span>
                      {nameOf(session)}{' '}
                      {session.current && <Badge kind="ok">{t('This device')}</Badge>}
                    </span>
                    <span className={styles.dim}>
                      {[clientName(session), session.usedIp].filter(Boolean).join(' · ')}
                    </span>
                  </div>
                </td>
                <td>{dateOf(session.createdAt)}</td>
                <td>{agoOr(session.usedAt, t('Not yet'))}</td>
                <td className={styles.end}>
                  {!session.current && <SignOut end={() => end(session)} />}
                </td>
              </Row>
            )}
          </Rows>
        )}
      </Answer>
    </>
  );
}
