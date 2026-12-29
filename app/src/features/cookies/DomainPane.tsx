import {
  ClipboardCopy,
  ClipboardPaste,
  Cookie,
  Download,
  MoreHorizontal,
  Plus,
  Trash2,
} from 'lucide-react';
import { memo } from 'react';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { askForCookie } from './AddCookie';
import styles from './CookiesTab.module.css';
import { CookieTable } from './CookieTable';
import type { Domain } from './domains';
import { askForText } from './PasteCookies';
import { copyHeader, exportCookies, removeDomain } from './state';

/** Typing in the search box does not redraw this table, so typing stays fluid with thousands of cookies. */
export const DomainPane = memo(function DomainPane({ domain }: { domain: Domain }) {
  const { name, cookies } = domain;
  return (
    <section aria-label={name} className={styles.pane}>
      <header className={styles.head}>
        <h2 className={styles.title} title={name}>
          {name}
        </h2>
        <Button size="sm" icon={Plus} onClick={() => void askForCookie(name)}>
          {t('Add cookie')}
        </Button>
        <Button size="sm" icon={ClipboardPaste} onClick={() => void askForText(name)}>
          {t('Paste…')}
        </Button>
        <Menu
          align="end"
          items={[
            {
              label: t('Copy as Cookie header'),
              icon: ClipboardCopy,
              disabled: !cookies.length,
              onSelect: () => copyHeader(cookies),
            },
            {
              label: t('Export this domain…'),
              icon: Download,
              disabled: !cookies.length,
              onSelect: () => void exportCookies(name),
            },
            '-',
            {
              label: t('Delete all cookies of this domain'),
              icon: Trash2,
              danger: true,
              disabled: !cookies.length,
              onSelect: () => void removeDomain(domain),
            },
          ]}
        >
          <IconButton label={t('More actions for this domain')} icon={MoreHorizontal} size="sm" />
        </Menu>
      </header>
      {cookies.length ? (
        <CookieTable cookies={cookies} />
      ) : (
        <EmptyState icon={Cookie} title={t('No cookies for {name} yet', { name })} />
      )}
    </section>
  );
});
