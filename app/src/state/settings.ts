import { useEffect } from 'react';
import { create } from 'zustand';
import type { AppSettings } from '@/engine/api';
import { call } from '@/engine/client';
import { setLanguage } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from './events';
import { writeLater } from './later';
import { changedFields, gather, type Patch, patched, settle } from './settingsPatch';
import { applyTheme } from './theme';

const SAVE_DELAY = 250;
const KEY = 'settings';

/** Has a value before the interface first draws. */
export const useSettings = create<AppSettings>(() => ({}) as AppSettings);

const useDefaults = create<{ defaults: AppSettings | null }>(() => ({ defaults: null }));

/** The settings as installed, to know which the user changed. `null` until read. */
export function useDefaultSettings(): AppSettings | null {
  const { defaults } = useDefaults();
  useEffect(() => {
    if (defaults) return;
    // Without the defaults only the changed marks are missing; settings can still be changed.
    call('settings.defaults').then(
      (defaults) => useDefaults.setState({ defaults }),
      () => {},
    );
  }, [defaults]);
  return defaults;
}

/** Fields the user changed that the engine has not accepted yet. */
const unsent: Patch = {};

/** News of changed settings arrived while `unsent` still covered part of the copy read. */
let isBehind = false;

/** Each read in flight gathers entries the user changed that its copy may not have. */
const reading = new Set<Patch>();

export async function loadSettings(): Promise<void> {
  const since: Patch = { ...unsent };
  reading.add(since);
  try {
    apply(patched(await call('settings.get'), since));
  } finally {
    reading.delete(since);
  }
}

export function changeSettings(change: Partial<AppSettings>): void {
  const now = useSettings.getState();
  const fields = changedFields(now as unknown as Patch, change);
  gather(unsent, fields);
  for (const since of reading) gather(since, fields);
  apply(patched(now, fields));
  writeLater(KEY, SAVE_DELAY, send, { isSent: true });
}

/** Send only the changed fields: the copy held here may be older than what another window wrote. */
async function send(): Promise<void> {
  const change = { ...unsent };
  if (!Object.keys(change).length) return;
  await call('settings.change', { change: change as Partial<AppSettings> });
  // A field changed again while it was being sent still has to be sent.
  settle(unsent, change);
  // Another window may have overwritten this very entry; without rereading the two windows differ forever.
  if (!isBehind || Object.keys(unsent).length) return;
  isBehind = false;
  void loadSettings();
}

function follow(): void {
  if (Object.keys(unsent).length) isBehind = true;
  void loadSettings();
}
onEngine('settingsChanged', follow);
onEngine('resync', follow);

function apply(settings: AppSettings): void {
  setLanguage(settings.language);
  useSettings.setState(settings, true);
  const zoom = settings.zoom / 100;
  platform.setZoom(zoom);
  // For places that must match something not scaling, like the macOS window close button.
  document.documentElement.style.setProperty('--zoom', String(zoom));
  applyTheme(settings);
}
