import type { AuditLine } from '@/engine/api';
import { t } from '@/i18n';
import { roleName } from './words';

const text = (value: unknown) => (typeof value === 'string' ? value : '');

/** Acts offered in the filter, in the order they are listed. */
export const ACTS = [
  'login',
  'password.change',
  'password.reset',
  'password.resetByOwner',
  'email.change',
  'twoFactor.on',
  'twoFactor.off',
  'twoFactor.codes',
  'twoFactor.recovery',
  'member.add',
  'member.role',
  'member.code',
  'member.off',
  'member.on',
  'workspace.member',
  'workspace.change',
  'workspace.remove',
  'workspace.restore',
  'key.create',
  'key.change',
  'key.rotate',
  'key.revoke',
  'service.create',
  'service.change',
  'service.delete',
  'login.reused',
  'session.revoke',
  'session.revokeOthers',
  'team.keyPolicy',
  'workspace.create',
  'item.delete',
  'server.setup',
  'server.settings',
  'server.restore',
  'backup.make',
  'backup.download',
];

/** What was done, as a phrase that follows the name of who did it. */
export function actName(act: string): string {
  if (act === 'login') return t('Signed in');
  if (act === 'password.change') return t('Changed their password');
  if (act === 'password.reset') return t('Set a password with a one-time code');
  if (act === 'password.resetByOwner') return t('Reset a password on the server machine');
  if (act === 'email.change') return t('Changed their email address');
  if (act === 'twoFactor.on') return t('Turned on two-factor sign-in');
  if (act === 'twoFactor.off') return t('Turned off two-factor sign-in');
  if (act === 'twoFactor.codes') return t('Made new recovery codes');
  if (act === 'twoFactor.recovery') return t('Used a recovery code');
  if (act === 'member.add') return t('Added a member');
  if (act === 'member.role') return t('Changed a role');
  if (act === 'member.code') return t('Made a one-time code');
  if (act === 'member.off') return t('Turned an account off');
  if (act === 'member.on') return t('Turned an account back on');
  if (act === 'workspace.member') return t('Changed workspace access');
  if (act === 'workspace.change') return t('Changed a workspace');
  if (act === 'workspace.remove') return t('Deleted a workspace');
  if (act === 'workspace.restore') return t('Restored a workspace');
  if (act === 'key.create') return t('Created an API key');
  if (act === 'key.change') return t('Changed an API key');
  if (act === 'key.rotate') return t('Rotated an API key');
  if (act === 'key.revoke') return t('Revoked an API key');
  if (act === 'service.create') return t('Created a service account');
  if (act === 'service.change') return t('Changed a service account');
  if (act === 'service.delete') return t('Deleted a service account');
  if (act === 'login.reused') return t('Refused a sign-in code used a second time');
  if (act === 'session.revoke') return t('Signed out a device');
  if (act === 'session.revokeOthers') return t('Signed out other devices');
  if (act === 'team.keyPolicy') return t('Changed the key lifetime limit');
  if (act === 'workspace.create') return t('Created a workspace');
  if (act === 'item.delete') return t('Deleted an item');
  if (act === 'server.setup') return t('Set up the server');
  if (act === 'server.settings') return t('Changed how long the server keeps things');
  if (act === 'server.restore') return t('Restored the server from a backup');
  if (act === 'backup.make') return t('Backed the server up');
  if (act === 'backup.download') return t('Downloaded a backup');
  // Anything else, such as a call refused at the door, is shown as the server wrote it.
  return act.replace(/^denied /, `${t('Refused')}: `);
}

/** One line of the log as a sentence a person can read. `names` maps account and workspace IDs. */
export function sentenceOf(line: AuditLine, names: Map<string, string>): string {
  const detail = (
    line.detail && typeof line.detail === 'object' && !Array.isArray(line.detail) ? line.detail : {}
  ) as Record<string, unknown>;
  const [kind, id = ''] = line.place.split(':');
  const known = names.get(id) ?? '';
  // Only the program on the server itself writes a line without an address: someone at the door who
  // gave a name nobody has is not it.
  const isMachine = !line.actor && !line.ip;
  const who = line.actorName ?? (isMachine ? t('Server machine') : t('Someone'));
  const about =
    kind === 'key'
      ? [text(detail.name), text(detail.account) !== who ? text(detail.account) : '']
          .filter(Boolean)
          .join(' · ')
      : kind === 'workspace'
        ? [
            ...new Set([
              known,
              text(detail.name),
              detail.role === undefined ? '' : roleName(text(detail.role)),
            ]),
          ]
            .filter(Boolean)
            .join(' · ')
        : kind === 'account' && id !== line.actor
          ? [known || text(detail.name), text(detail.role) && roleName(text(detail.role))]
              .filter(Boolean)
              .join(' · ')
          : text(detail.name);
  const times = line.times > 1 ? ` (${t('{count} times', { count: line.times })})` : '';
  // The act's own name says it was done, which a refused one was not.
  const what =
    !line.allowed && line.act === 'login' ? t('Was refused a sign-in') : actName(line.act);
  const reach = detail.takeover === true ? ` (${t("a workspace they couldn't open")})` : '';
  return `${who}: ${what}${about ? ` — ${about}` : ''}${reach}${times}`;
}
