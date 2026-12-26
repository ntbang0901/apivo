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

/** Gõ ở ô tìm thì bảng này không phải vẽ lại, nên kho có cả nghìn cookie vẫn gõ được liền tay. */
export const DomainPane = memo(function DomainPane({ domain }: { domain: Domain }) {
  const { name, cookies } = domain;
  return (
    <section aria-label={name} className={styles.pane}>
      <header className={styles.head}>
        <h2 className={styles.title} title={name}>
          {name}
        </h2>
        <Button size="sm" icon={Plus} onClick={() => void askForCookie(name)}>
          {t('Thêm cookie')}
        </Button>
        <Button size="sm" icon={ClipboardPaste} onClick={() => void askForText(name)}>
          {t('Dán…')}
        </Button>
        <Menu
          align="end"
          items={[
            {
              label: t('Chép thành header Cookie'),
              icon: ClipboardCopy,
              disabled: !cookies.length,
              onSelect: () => copyHeader(cookies),
            },
            {
              label: t('Xuất tên miền này…'),
              icon: Download,
              disabled: !cookies.length,
              onSelect: () => void exportCookies(name),
            },
            '-',
            {
              label: t('Xóa mọi cookie của tên miền này'),
              icon: Trash2,
              danger: true,
              disabled: !cookies.length,
              onSelect: () => void removeDomain(domain),
            },
          ]}
        >
          <IconButton label={t('Việc khác với tên miền này')} icon={MoreHorizontal} size="sm" />
        </Menu>
      </header>
      {cookies.length ? (
        <CookieTable cookies={cookies} />
      ) : (
        <EmptyState icon={Cookie} title={t('Chưa có cookie nào cho {name}', { name })} />
      )}
    </section>
  );
});
