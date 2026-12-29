import { useState } from 'react';
import type { Look, WorkspaceInfo } from '@/engine/api';
import { t } from '@/i18n';
import { writeLater } from '@/state/later';
import { lookOf } from '@/state/look';
import { paintWorkspace, workspaceTitle } from '@/state/session';
import { useSettings } from '@/state/settings';
import { colorsFor, looksLikeDanger, wearLook } from '@/styles/look';
import { otherKind, type Theme, themeFor, themeOr } from '@/styles/themes';
import { Button } from '@/ui/Button';
import { Segmented } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './LookPicker.module.css';
import { LookSample } from './LookSample';
import { Swatches } from './Swatches';

const PLAIN: Look = { accent: '', tint: 'none' };
/** Dragging in the system color picker gives dozens of colors a second. */
const DELAY = 250;

/** Accent color, background tint, and who sees the color. */
export function LookPicker({ workspace }: { workspace: WorkspaceInfo }) {
  const { id, ownLook, sharedLook } = workspace;
  const [trying, setTrying] = useState<Look | null>(null);
  const [place, setPlace] = useState<'own' | 'shared' | null>(null);
  const isShared = (place ?? (sharedLook && !ownLook ? 'shared' : 'own')) === 'shared';
  const themes = useSampleThemes();
  const look = trying ?? lookOf(workspace) ?? PLAIN;

  const paint = (next: Look | null, shared: boolean) => {
    const shown = next ?? (shared ? null : sharedLook) ?? PLAIN;
    setTrying(shown);
    wearLook(shown);
    writeLater(`workspace look ${id}`, DELAY, async () => {
      try {
        await paintWorkspace(next, shared);
      } catch (error) {
        toastError(t("Couldn't change the color"), error);
        wearLook(lookOf(workspace));
      }
      setTrying((now) => (now === shown ? null : now));
    });
  };
  const choose = (accent: string) => {
    if (accent) return paint({ accent, tint: look.accent ? look.tint : 'soft' }, isShared);
    // The shared color is still in the file, so this machine has to remember not to use it.
    paint(!isShared && sharedLook ? PLAIN : null, isShared);
  };
  const move = (next: 'own' | 'shared') => {
    setPlace(next);
    if (look.accent) paint(look, next === 'shared');
  };

  return (
    <div className={styles.picker}>
      <Swatches accent={look.accent} onChoose={choose} />
      {look.accent && (
        <>
          <Notes accent={look.accent} themes={themes} />
          <div className={styles.line}>
            <span>{t('Tint the background')}</span>
            <Segmented
              label={t('Tint the background')}
              size="md"
              value={look.tint}
              options={[
                { value: 'none', label: t('None') },
                { value: 'soft', label: t('Light§weight') },
                { value: 'strong', label: t('Strong') },
              ]}
              onChange={(tint) => paint({ ...look, tint }, isShared)}
            />
          </div>
          <div className={styles.samples}>
            {themes.map((theme) => (
              <LookSample
                key={theme.id}
                look={look}
                theme={theme}
                name={workspaceTitle(workspace)}
              />
            ))}
          </div>
          <div className={styles.line}>
            <span>{t('Who sees this color')}</span>
            <Segmented
              label={t('Who sees this color')}
              size="md"
              value={isShared ? 'shared' : 'own'}
              options={[
                { value: 'own', label: t('Only this machine') },
                { value: 'shared', label: t('Everyone who opens it') },
              ]}
              onChange={move}
            />
          </div>
        </>
      )}
      {ownLook && sharedLook && (
        <div className={styles.line}>
          <span className={styles.note}>
            {t(
              'The workspace also has a shared color in {manifest}, which this machine is not using.',
              { manifest: workspace.manifest },
            )}
          </span>
          <Button
            size="sm"
            onClick={() => {
              setPlace(null);
              paint(null, false);
            }}
          >
            {t('Use the shared color')}
          </Button>
        </div>
      )}
    </div>
  );
}

/** One light and one dark theme, preferring the ones the user has chosen. */
function useSampleThemes(): Theme[] {
  const settings = useSettings();
  if (settings.theme === 'system') {
    return [themeFor(settings, 'light'), themeFor(settings, 'dark')];
  }
  const own = themeFor(settings, settings.theme);
  const other = themeOr(own.pair ?? '', otherKind(own.kind));
  return own.kind === 'light' ? [own, other] : [other, own];
}

function Notes({ accent, themes }: { accent: string; themes: Theme[] }) {
  const isShifted = themes.some(
    (theme) => colorsFor({ accent, tint: 'none' }, theme).accent !== accent,
  );
  return (
    <>
      {looksLikeDanger(accent) && (
        <p className={styles.danger}>
          {t(
            'This color is close to the red used for errors and production environments, so it is easy to misread.',
          )}
        </p>
      )}
      {isShifted && (
        <p className={styles.note}>
          {t(
            'The app adjusts how bright this color is in each theme so text stays readable, as shown below.',
          )}
        </p>
      )}
    </>
  );
}
