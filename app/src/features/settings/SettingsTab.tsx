import { Settings } from 'lucide-react';
import { type RefObject, useEffect, useRef } from 'react';
import { flash } from '@/editor/place';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { isFresh, reached, useTarget } from '@/state/reveal';
import { SETTINGS, useSettingsPage } from '@/state/settingsPage';
import styles from './SettingsTab.module.css';

export function SettingsTab() {
  const pages = contributions('settings');
  const [current, choose] = useSettingsPage();
  const box = useRef<HTMLDivElement>(null);
  useWantedRow(box);
  const page = pages.find(({ id }) => id === current) ?? pages[0];
  if (!page) return null;
  const Page = page.component;
  return (
    <div className={styles.tab}>
      <nav className={styles.pages} aria-label={t('Các trang cài đặt')}>
        {pages.map(({ id, title, icon: Icon }) => (
          <button
            key={id}
            type="button"
            aria-current={id === page.id ? 'page' : undefined}
            className={styles.link}
            onClick={() => choose(id)}
          >
            <Icon size={15} aria-hidden />
            {title()}
          </button>
        ))}
      </nav>
      <div ref={box} className={styles.page}>
        <h2 className={styles.title}>{page.title()}</h2>
        <Page />
      </div>
    </div>
  );
}

const CONTROLS = 'input, button, [tabindex="0"]';

/** Người dùng chọn một dòng cài đặt trong bảng lệnh: cuộn tới đó và đặt con trỏ vào chỗ chỉnh. */
function useWantedRow(box: RefObject<HTMLElement | null>): void {
  const target = useTarget((state) => (state.target?.id === SETTINGS ? state.target : null));
  useEffect(() => {
    if (!target || !isFresh(target)) return;
    const rows = box.current?.querySelectorAll<HTMLElement>('[data-setting]') ?? [];
    const row = [...rows].find(({ dataset }) => dataset.setting === target.pointer);
    if (!row) return;
    row.scrollIntoView({ block: 'center' });
    row.querySelector<HTMLElement>(CONTROLS)?.focus({ preventScroll: true });
    flash(row);
    reached(target);
  }, [target, box]);
}

export function SettingsLabel() {
  return (
    <>
      <Settings size={14} aria-hidden />
      <span>{t('Cài đặt')}</span>
    </>
  );
}
