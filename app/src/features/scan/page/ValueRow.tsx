import { ChevronDown, ChevronRight, Ellipsis, ExternalLink } from 'lucide-react';
import type { ScanPlace, ScanValue } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Checkbox } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import { kindOfSecret, placeOfSecret } from '../describe';
import { isInPreset, isPlainFile } from '../presets';
import { keepValues, markValues, openFound, vaultValue } from './handle';
import { confidenceName, needsAction, statusName } from './rows';
import styles from './ScanTab.module.css';
import { closePlaces, readPlaces, useScanPage } from './state';

/** Những cách xử lý dùng được cho các giá trị này. */
export function actionsFor(values: ScanValue[]): MenuEntry[] {
  const written = values.filter(({ places, status }) => places > 0 && status !== 'ignored');
  const [only] = values.length === 1 ? written : [];
  return [
    {
      label: t('Move to a secret variable'),
      disabled: !written.length,
      onSelect: () => void keepValues(written),
    },
    ...(only ? [{ label: t('Move to the vault…'), onSelect: () => void vaultValue(only) }] : []),
    '-',
    { label: t('Key revoked'), onSelect: () => void markValues(values, 'revoked') },
    { label: t('Accept as it is'), onSelect: () => void markValues(values, 'accepted') },
    {
      label: t('Not a secret…'),
      disabled: values.every(({ status }) => status === 'ignored'),
      onSelect: () => void markValues(values, 'ignored'),
    },
    {
      label: t('Reopen'),
      disabled: values.every(({ status }) => status === 'new'),
      onSelect: () => void markValues(values, 'new'),
    },
  ];
}

interface Props {
  value: ScanValue;
  /** Tên những workspace đang viết giá trị này. */
  workspaces: string;
  picked: boolean;
  onPick: (on: boolean) => void;
}

export function ValueRow({ value, workspaces, picked, onPick }: Props) {
  const places = useScanPage((page) => page.places[value.key]);
  const isKeeping = useScanPage((page) => page.isKeeping);
  const isOpen = places !== undefined;
  const kind = kindOfSecret(value);
  const toggle = () => (isOpen ? closePlaces(value.key) : void readPlaces(value.key));
  return (
    <li className={styles.value}>
      <div className={styles.row}>
        <Checkbox
          label={t('Select {name}', { name: `${kind} ${value.masked}` })}
          hideLabel
          checked={picked}
          onChange={onPick}
        />
        <button type="button" className={styles.main} aria-expanded={isOpen} onClick={toggle}>
          {isOpen ? <ChevronDown size={14} aria-hidden /> : <ChevronRight size={14} aria-hidden />}
          <span className={styles.words}>
            <span className={styles.head}>
              <span className={styles.kind}>{kind}</span>
              <code className={styles.code}>{value.masked}</code>
            </span>
            <span className={styles.where}>
              {value.places ? (
                <>
                  {t('{count} {count:place|places}', { count: value.places })} · {workspaces}
                  {value.example && (
                    <>
                      {' · '}
                      {t('{place} in “{name}”', {
                        place: placeOfSecret(value.example),
                        name: value.example.name,
                      })}
                    </>
                  )}
                </>
              ) : (
                t('No longer in any file')
              )}
            </span>
          </span>
        </button>
        <span className={styles.confidence} data-level={value.confidence}>
          {confidenceName(value.confidence)}
        </span>
        <span className={styles.status} data-open={needsAction(value) || undefined}>
          {statusName(value)}
        </span>
        <span className={styles.act}>
          {value.status === 'new' && value.places > 0 && (
            <Button size="sm" disabled={isKeeping} onClick={() => void keepValues([value])}>
              {t('Move to a secret variable')}
            </Button>
          )}
        </span>
        <Menu items={actionsFor([value])} align="end">
          <IconButton label={t('Actions')} icon={Ellipsis} size="sm" />
        </Menu>
      </div>
      {value.committed && needsAction(value) && <Committed manage={value.manage} />}
      {value.reason && value.status !== 'new' && (
        <div className={styles.note}>{t('Reason: {reason}', { reason: value.reason })}</div>
      )}
      {places && <Places places={places} />}
      {places && <Seen value={value} />}
    </li>
  );
}

function Committed({ manage }: { manage: string | null }) {
  const open = (url: string) =>
    platform.openExternal(url).catch((error) => toastError(t("Couldn't open the browser"), error));
  return (
    <div className={styles.committed}>
      <span>
        {t(
          'It has been committed, so moving it is not enough: revoke the key or change the password.',
        )}
      </span>
      {manage && (
        <Button size="sm" variant="ghost" icon={ExternalLink} onClick={() => void open(manage)}>
          {t('Manage keys')}
        </Button>
      )}
    </div>
  );
}

function Seen({ value }: { value: ScanValue }) {
  const now = useToday();
  return (
    <div className={styles.note}>
      {t('First seen {first}, last seen {last}.', {
        first: momentOf(value.firstSeen, now),
        last: momentOf(value.lastSeen, now),
      })}
    </div>
  );
}

function nameOf(place: ScanPlace): string {
  if (isInPreset(place)) return t('Header preset “{name}”', { name: place.name });
  return place.name || (isPlainFile(place) ? place.item : t('Broken file'));
}

function partOf(place: ScanPlace): string {
  if (isInPreset(place)) return t('Header {name}', { name: place.field });
  return place.pointer ? placeOfSecret(place) : t('Comment in the file');
}

function Places({ places }: { places: ScanPlace[] }) {
  return (
    <ul className={styles.places}>
      {places.map((place) => (
        <li key={`${place.workspace} ${place.item} ${place.pointer} ${place.from}`}>
          <span className={styles.place}>
            <span className={styles.where}>{place.workspaceName}</span>
            <span>{nameOf(place)}</span>
            {place.name && <span className={styles.where}>{partOf(place)}</span>}
            {place.ignored && <span className={styles.where}>{t('ignored')}</span>}
          </span>
          {(!isPlainFile(place) || isInPreset(place)) && (
            <Button
              size="sm"
              variant="ghost"
              aria-label={t('Open {name}', { name: place.name })}
              onClick={() => void openFound(place)}
            >
              {t('Open')}
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}
