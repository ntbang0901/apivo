import { Code, Download, RotateCcw, SquareArrowOutUpRight } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { VisualizerView } from '@/engine/api';
import { blobUrl, call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { useSettings } from '@/state/settings';
import { openTab } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { useRefreshed } from '../parts/useLoaded';
import { isHandshake, requestedLink } from './link';
import styles from './Page.module.css';
import { usePageTheme } from './theme';

export const TAB = 'visualizer';

const words = (name: string) => ({
  title: name ? `${name} · ${t('Visualizer page')}` : t('Visualizer page'),
  error: t('Error in the visualizer page'),
  blocked: t('The visualizer page was blocked from doing something'),
  blockedWhy: t(
    'only scripts, CSS, images and fonts over https can be loaded; network calls are not possible',
  ),
  broken: t('The Handlebars template has an error'),
  line: t('Template line'),
});

const versions = new WeakMap<VisualizerView, number>();
let latest = 0;

/** A number per `view`, cheaper than comparing the page's data after every render. */
function versionOf(view: VisualizerView): number {
  const known = versions.get(view);
  if (known !== undefined) return known;
  latest += 1;
  versions.set(view, latest);
  return latest;
}

interface Props {
  id: string;
  view: VisualizerView;
  /** Already in its own tab, so no button to open a tab. */
  isOwnTab?: boolean;
}

/** The page built by the script, with the buttons acting on it. */
export function Page({ id, view, isOwnTab = false }: Props) {
  const theme = usePageTheme();
  const language = useSettings((settings) => settings.language);
  const name = useDocs(({ docs }) => (docs[id] ? shownName(docs[id]) : ''));
  const isRequest = useDocs(({ docs }) => id in docs);
  const [reloads, setReloads] = useState(0);
  // Rerunning tests keeps `report.id`, so a new page has to be recognized by `view` itself.
  const key = JSON.stringify([versionOf(view), theme, language, reloads]);
  const { value: page, problem } = useRefreshed(key, () =>
    call('visualizer.page', { ...view, theme, language, words: words(name) }),
  );
  return (
    <div className={styles.page}>
      <div className={styles.tools}>
        <IconButton
          label={t('Reload page')}
          icon={RotateCcw}
          size="sm"
          onClick={() => setReloads(reloads + 1)}
        />
        {!isOwnTab && isRequest && (
          <IconButton
            label={t('Open in its own tab')}
            icon={SquareArrowOutUpRight}
            size="sm"
            onClick={() => openTab({ type: TAB, id })}
          />
        )}
        <IconButton
          label={t('Save as HTML file…')}
          icon={Download}
          size="sm"
          disabled={!page}
          onClick={() => page && void save(page.name)}
        />
        {platform.inspectVisualizer && (
          <IconButton
            label={t('Inspect visualizer page')}
            icon={Code}
            size="sm"
            onClick={platform.inspectVisualizer}
          />
        )}
      </div>
      {problem && <Banner kind="error">{problem}</Banner>}
      {/* A new address builds a new frame, so the window's history does not grow. */}
      {page && <Frame key={page.name} name={page.name} />}
    </div>
  );
}

function Frame({ name }: { name: string }) {
  const frame = useRef<HTMLIFrameElement>(null);
  useEffect(() => {
    let channel: MessagePort | undefined;
    const open = ({ data }: MessageEvent) => {
      const url = requestedLink(data);
      if (!url) return;
      void platform.openExternal(url);
      toast(t('Opened the link in your browser'), { description: url });
    };
    // Only the first channel is listened to: it is set up by the app's part of the page, before any script of
    // the template.
    const listen = (event: MessageEvent) => {
      if (channel || event.source !== frame.current?.contentWindow || !isHandshake(event.data)) {
        return;
      }
      channel = event.ports[0];
      if (channel) channel.onmessage = open;
    };
    window.addEventListener('message', listen);
    return () => {
      window.removeEventListener('message', listen);
      channel?.close();
    };
  }, []);
  return (
    <iframe
      ref={frame}
      className={styles.frame}
      title={t('Visualizer page')}
      // Never add `allow-same-origin`: scripts in the page could read the whole app.
      sandbox="allow-scripts"
      src={blobUrl(name)}
    />
  );
}

async function save(name: string): Promise<void> {
  try {
    const path = await platform.pickSavePath({
      title: t('Save visualizer page'),
      name: 'trang-hien-thi.html',
    });
    if (!path) return;
    await call('visualizer.save', { name, path });
    toast(t('Visualizer page saved'), {
      kind: 'ok',
      description: path,
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  } catch (error) {
    toastError(t("Couldn't save the visualizer page"), error);
  }
}
