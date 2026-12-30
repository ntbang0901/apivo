import type { MemberInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { act } from './confirm';
import { showInvitation } from './Invite';
import { roleName } from './words';

export async function setRole(server: string, one: MemberInfo, role: string): Promise<boolean> {
  const done = await act(server, t("Couldn't change the role"), () =>
    call('remote.changeMember', { server, member: one.id, role }),
  );
  if (done)
    toast(t('{name} is now {role}', { name: one.name, role: roleName(role) }), { kind: 'ok' });
  return done !== null;
}

export async function newCode(server: string, one: MemberInfo): Promise<void> {
  if (one.joined) {
    const agreed = await confirm({
      title: t('Reset the password of {name}?', { name: one.name }),
      message: t(
        'You get a one-time code to send them. With it they choose a new password, and every device signed in now is signed out.',
      ),
      confirmLabel: t('Get code'),
    });
    if (!agreed) return;
  }
  const made = await act(server, t("Couldn't make a code"), () =>
    call('remote.memberCode', { server, member: one.id }),
  );
  if (made) await showInvitation(made.value);
}

export async function turnOff(server: string, one: MemberInfo): Promise<boolean> {
  const agreed = await confirm({
    title: one.joined
      ? t('Turn off the account of {name}?', { name: one.name })
      : t('Revoke the invitation of {name}?', { name: one.name }),
    message: one.joined
      ? t(
          "Every device of theirs is signed out and their API keys stop working for good. What they put on the server stays. Copies already on their machine stay there: the app can't remove them.",
        )
      : t('Their one-time code stops working.'),
    confirmLabel: one.joined ? t('Turn off account') : t('Revoke invitation'),
    danger: true,
  });
  if (!agreed) return false;
  const done = await act(server, t("Couldn't turn the account off"), () =>
    call('remote.changeMember', { server, member: one.id, active: false }),
  );
  return done !== null;
}

export async function turnOn(server: string, one: MemberInfo): Promise<boolean> {
  const done = await act(server, t("Couldn't turn the account on"), () =>
    call('remote.changeMember', { server, member: one.id, active: true }),
  );
  if (done) toast(t('{name} can sign in again', { name: one.name }), { kind: 'ok' });
  return done !== null;
}
