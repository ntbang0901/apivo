import clsx from 'clsx';
import { ClipboardCopy, Download, Trash2 } from 'lucide-react';
import type { KeyboardEvent } from 'react';
import { t } from '@/i18n';
import { ContextMenu } from '@/ui/Menu';
import { SearchField } from '@/ui/TextField';
import { useCookieDomain } from '../parts/cookies';
import styles from './CookiesTab.module.css';
import type { Domain } from './domains';
import { copyHeader, exportCookies, removeDomain } from './state';

interface Props {
  domains: Domain[];
  current: string;
  query: string;
  onSearch: (query: string) => void;
}

const idOf = (name: string) => `domain-${name}`;

export function DomainList({ domains, current, query, onSearch }: Props) {
  const at = domains.findIndex(({ name }) => name === current);
  const choose = (domain: Domain | undefined) => {
    if (!domain) return;
    useCookieDomain.setState({ domain: domain.name });
    document.getElementById(idOf(domain.name))?.scrollIntoView({ block: 'nearest' });
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const domain = domains[at];
    const mod = event.metaKey || event.ctrlKey;
    const keys: Record<string, () => unknown> = {
      ArrowDown: () => choose(domains[at + 1]),
      ArrowUp: () => choose(domains[at - 1]),
      Home: () => choose(domains[0]),
      End: () => choose(domains.at(-1)),
      Delete: () => domain && removeDomain(domain),
      ...(mod ? { Backspace: () => domain && removeDomain(domain) } : {}),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
  const domainAt = (target: Element) => {
    const name = target.closest<HTMLElement>('[data-domain]')?.dataset.domain;
    return domains.find((domain) => domain.name === name);
  };
  return (
    <div className={styles.domains}>
      <div className={styles.search}>
        <SearchField
          label={t('Search domains and cookie names')}
          value={query}
          onChange={onSearch}
        />
      </div>
      <ContextMenu
        items={(target) => {
          const domain = domainAt(target);
          if (!domain) return [];
          choose(domain);
          return [
            {
              label: t('Copy as Cookie header'),
              icon: ClipboardCopy,
              onSelect: () => copyHeader(domain.cookies),
            },
            {
              label: t('Export this domain…'),
              icon: Download,
              onSelect: () => void exportCookies(domain.name),
            },
            '-',
            {
              label: t('Delete all cookies of this domain'),
              icon: Trash2,
              shortcut: 'Mod+Backspace',
              danger: true,
              onSelect: () => void removeDomain(domain),
            },
          ];
        }}
      >
        <div
          role="listbox"
          tabIndex={0}
          aria-label={t('Domain')}
          aria-activedescendant={at >= 0 ? idOf(current) : undefined}
          className={styles.list}
          onKeyDown={press}
          onClick={(event) => choose(domainAt(event.target as Element))}
        >
          {domains.map(({ name, cookies }) => (
            // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
            <div
              key={name}
              id={idOf(name)}
              role="option"
              data-domain={name}
              aria-selected={name === current}
              className={clsx(styles.domain, name === current && styles.current)}
            >
              <span className={styles.name} title={name}>
                {name}
              </span>
              <span className={styles.count}>{cookies.length}</span>
            </div>
          ))}
          {!domains.length && <p className={styles.none}>{t('Nothing matches')}</p>}
        </div>
      </ContextMenu>
    </div>
  );
}
