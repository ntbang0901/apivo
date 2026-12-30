import { t } from '@/i18n';

/** Whether a backup left the server lately. The line above every page is about this one. */
export const OFF_SITE = 'off-site';

const NAMES: Record<string, () => string> = {
  'data-folder': () => t('Data folder'),
  permissions: () => t('File permissions'),
  disk: () => t('Disk space'),
  database: () => t('Database'),
  clock: () => t('Clock'),
  certificate: () => t('Certificate'),
  address: () => t('Server address'),
  exposure: () => t('Open to the Internet'),
  backup: () => t('Backups'),
  [OFF_SITE]: () => t('Copies elsewhere'),
  'backup-disk': () => t('Where backups are kept'),
  'recovery-code': () => t('Server recovery code'),
  version: () => t('Version'),
};

/** A newer server may check things this app has no name for. */
export const checkName = (id: string): string => NAMES[id]?.() ?? id;
