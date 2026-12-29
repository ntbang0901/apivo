import { useState } from 'react';
import type { ContentKind, MediaPiece, ViewInfo, ViewOf } from '@/engine/api';
import { responseUrl } from '@/engine/client';
import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';
import { EventsView } from './EventsView';
import { ImageView } from './ImageView';
import styles from './Preview.module.css';
import { TableView } from './TableView';
import { Unreadable } from './Unreadable';
import { usePlayable } from './usePlayable';

interface Props {
  view: ViewOf;
  info: ViewInfo;
}

/** The content in its most readable form: page, image, audio, video, table or events. */
export function Preview({ view, info: { kind, charset, svg, piece } }: Props) {
  const url = responseUrl(view.id);
  if (kind === 'events') return <EventsView view={view} />;
  if (kind === 'html') {
    return (
      <iframe
        title={t('Page returned by the server')}
        src={responseUrl(`${view.id}/page/${charset}`)}
        sandbox=""
        className={styles.page}
      />
    );
  }
  if (svg) return <ImageView url={responseUrl(`${view.id}/svg`)} />;
  if (kind === 'pdf') return <iframe title="PDF" src={url} className={styles.page} />;
  if (kind === 'image') return <ImageView url={url} />;
  if (piece) return <PieceOnly piece={piece} />;
  if (kind === 'audio' || kind === 'video') return <Player kind={kind} url={url} />;
  return <TableView view={view} />;
}

/** WebKit's player given a fragment leaves a black box and says nothing. */
function PieceOnly({ piece }: { piece: MediaPiece }) {
  if (piece === 'opening') {
    return (
      <EmptyState title={t('This response is only the start of the file')}>
        {t(
          'It describes the file but holds no picture or sound to play. The request asks for one part of the file, usually through a Range header or parameters like bytestart and byteend. Remove them and send again to get the whole file.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState title={t('This response is only a middle part of the file')}>
      {t(
        "It can't play on its own without the start of the file. The request asks for one part of the file, usually through a Range header or parameters like bytestart and byteend. Remove them and send again to get the whole file.",
      )}
    </EmptyState>
  );
}

function Player({ kind, url: source }: { kind: ContentKind; url: string }) {
  const [failed, setFailed] = useState(false);
  const fail = () => setFailed(true);
  const url = usePlayable(source, fail);
  if (failed) return <Unreadable title={t("This content can't be played")} />;
  if (!url) return null;
  return (
    <div className={styles.media}>
      {/* biome-ignore lint/a11y/useMediaCaption: content from a server comes without captions */}
      {kind === 'audio' && <audio src={url} controls onError={fail} />}
      {/* biome-ignore lint/a11y/useMediaCaption: content from a server comes without captions */}
      {kind === 'video' && <video src={url} controls className={styles.fit} onError={fail} />}
    </div>
  );
}
