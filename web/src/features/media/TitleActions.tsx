import { Download, Play } from "lucide-react";
import { useContext } from "react";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import { Button } from "../../components/Button/Button";
import { AlertDialog } from "../../components/Overlay/AlertDialog";
import { finished } from "../activity/status";
import { DownloadContext } from "../activity/useDownloads";
import { FreeSpace } from "../capacity/Capacity";
import { bytes } from "../capacity/sizes";
import { DownloadOptions } from "./options/DownloadOptions";
import { audioChoices } from "./options/preferences";
import { useTitleRequests } from "./options/Requests";
import { Removal } from "./seasons/Removal";
import styles from "./TitleActions.module.css";
import { usePlayback } from "./usePlayback";

type Props = { id: string; name: string; kind: TitleKind; watch?: string };

function Primary({ id, kind }: Props) {
  const {
    selection,
    ready,
    change,
    downloadsConfigured,
    administrator,
    choosing,
    setChoosing,
    busy,
  } = useTitleRequests();
  const { snapshot } = useContext(DownloadContext);
  const transfer = snapshot?.downloads.find((download) => download.mediaIds.includes(id));
  const item = selection?.selected.find((row) => row.mediaId === id);
  if (!downloadsConfigured)
    return administrator ? (
      <a className={styles.setup} href="/settings?tab=connections">
        Connect a download client
      </a>
    ) : (
      <span>Downloads aren’t configured.</span>
    );
  if (kind === TitleKind.SERIES)
    return (
      <Button
        disabled={busy}
        aria-expanded={choosing}
        variant={choosing ? "secondary" : "primary"}
        onClick={() => setChoosing(!choosing)}
      >
        {!choosing && <Download aria-hidden />}
        {choosing ? "Close selection" : selection?.selected.length ? "Choose episodes" : "Download"}
      </Button>
    );
  if (item?.downloadId || transfer)
    return (
      <a className={styles.setup} href="/activity">
        {finished(transfer?.progress) ? "Adding to Jellyfin" : "View progress"}
        {transfer?.progress &&
          !finished(transfer.progress) &&
          ` · ${Math.floor(transfer.progress.fraction * 100)}%`}
      </a>
    );
  if (item)
    return (
      <>
        <span role="status">
          {item.requiredBytes != null
            ? `Not enough space · ${bytes(item.requiredBytes)} needed${item.availableBytes !== undefined ? `, ${bytes(item.availableBytes)} available` : ""}`
            : item.matchUnavailable
              ? "Found a match, but couldn’t start the download"
              : item.incompleteSearch
                ? "Search incomplete"
                : "Requested"}
        </span>
        {item.affectedMediaIds.length <= 1 && (
          <Button
            disabled={!ready}
            variant="secondary"
            onClick={() => change({ kind: "cancel", id: item.acquisitionId })}
          >
            Cancel request
          </Button>
        )}
      </>
    );
  const label = kind === TitleKind.SEASON ? "Download season" : "Download";
  return (
    <Button disabled={!ready} onClick={() => change({ kind: "download", id })}>
      <Download aria-hidden />
      {label}
    </Button>
  );
}

export function TitleActions(props: Props) {
  const {
    selection,
    choosing,
    value,
    setDraft,
    busy,
    loading,
    administrator,
    downloadsConfigured,
    ready,
    retentionChanged,
    change,
    failed,
    error,
    retry,
    removal,
    review,
  } = useTitleRequests();
  const { name, id } = props;
  const { snapshot } = useContext(DownloadContext);
  const managed = selection?.selected.find((row) => row.mediaId === id && row.downloadId);
  const transfer = snapshot?.downloads.find((job) => job.id === managed?.downloadId);
  const cancelling =
    !!transfer && !finished(transfer.progress) && managed?.affectedMediaIds.length === 1;
  const ids = new Set(selection?.selected.map((row) => row.mediaId));
  const downloaded =
    snapshot?.downloads.some(
      (job) => finished(job.progress) && job.mediaIds.some((key) => ids.has(key)),
    ) ?? false;
  const { url: watch, label } = usePlayback(id, props.watch, downloaded);
  const canWatch = watch && /^https?:\/\//i.test(watch);
  const retention =
    administrator &&
    downloadsConfigured &&
    props.kind !== TitleKind.SPECIALS &&
    props.kind !== TitleKind.MOVIE_FRANCHISE;
  return (
    <div className={styles.fields}>
      <div className={styles.buttons}>
        {canWatch && (
          <a href={watch} className={styles.watch}>
            <Play size={18} fill="currentColor" aria-hidden />
            {label}
          </a>
        )}
        {downloaded && !canWatch && props.kind === TitleKind.SERIES && (
          <a className={styles.setup} href="/activity">
            Adding to Jellyfin
          </a>
        )}
        {(!canWatch || props.kind === TitleKind.SERIES) && <Primary {...props} />}
        {managed && (
          <Button variant="ghost" disabled={!ready} onClick={() => review({ items: [managed] })}>
            {cancelling ? "Cancel download" : "Delete download"}
          </Button>
        )}
        {downloadsConfigured && !loading && !failed && (
          <DownloadOptions
            disabled={busy}
            value={value}
            onChange={setDraft}
            languages={audioChoices(value.language)}
            showRetention={retention}
          />
        )}
      </div>
      {downloadsConfigured && <FreeSpace ids={selection?.selected.map((row) => row.mediaId)} />}
      {removal && <Removal cancelling={cancelling} {...removal} id={id} name={name} />}
      {selection?.futureRequestedBy && !choosing && (
        <AlertDialog
          title="Stop future episodes?"
          description="Existing requests and downloads will stay in the shared library."
          trigger={
            <Button variant="secondary" disabled={!ready}>
              Stop future episodes
            </Button>
          }
          confirmLabel="Stop future episodes"
          onConfirm={() => change({ kind: "stop", id })}
        >
          {name}
        </AlertDialog>
      )}
      {retention && retentionChanged && (
        <Button
          variant="secondary"
          disabled={!ready}
          onClick={() => change({ kind: "retention", id: props.id })}
        >
          Save retention for this title
        </Button>
      )}
      {failed && (
        <Button variant="ghost" onClick={retry}>
          Retry loading request settings
        </Button>
      )}
      {error && !choosing && (
        <span role="alert">Couldn’t update the request. Check the connection and try again.</span>
      )}
    </div>
  );
}
