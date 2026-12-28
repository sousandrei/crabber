import { useState } from "react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import type { ConnectionProps } from "../admin/Connections";
import { policies } from "../admin/LibrarySettings";
import { useValidation } from "../admin/SaveSettings";
import styles from "./Setup.module.css";

export function Review({
  draft,
  setup,
  settings,
  saving,
  setSaving,
  back,
  ids,
}: ConnectionProps & { setSaving: (v: boolean) => void; back: () => void; ids: string[] }) {
  const { api } = useSession();
  const { valid, error, failed, retry, completed: detected } = useValidation(draft);
  const [waiting, setWaiting] = useState(false);
  const media = draft.media ?? settings.media;
  const completed = detected ?? draft.sabnzbd?.complete ?? settings.usenetComplete;
  const clients = [
    (draft.qbittorrent || setup.torrents) && "qBittorrent",
    (draft.sabnzbd || setup.usenet) && "SABnzbd",
  ].filter(Boolean);
  const policy =
    policies.find((p) => p.policy === (draft.retention ?? setup.retention)) ?? policies[0];

  async function reconnect() {
    setWaiting(false);
    for (let attempt = 0; attempt < 20; attempt++) {
      await new Promise((resolve) => setTimeout(resolve, 750));
      try {
        const status = await api.setup.getSetup({}, { timeoutMs: 2000 });
        if (status.complete) {
          location.replace("/");
          return;
        }
      } catch {
        /* The listener closes briefly while Crabber reloads. */
      }
    }
    setWaiting(true);
  }

  async function finish() {
    if (!valid || saving) return;
    setSaving(true);
    try {
      await api.setup.completeSetup({ settings: draft }, { timeoutMs: 120_000 });
    } catch (cause) {
      failed(cause);
      setSaving(false);
      return;
    }
    await reconnect();
  }

  return (
    <>
      <div className={styles.locations}>
        {media && (
          <div>
            <span>Media folder</span>
            <span>{media}</span>
          </div>
        )}
        {completed && completed !== media && (
          <div>
            <span>Completed NZBs</span>
            <span>{completed}</span>
          </div>
        )}
        {draft.jellyfinMedia && (
          <div>
            <span>Jellyfin path</span>
            <span>{draft.jellyfinMedia}</span>
          </div>
        )}
        <div>
          <span>Downloads</span>
          <span>{clients.join(", ") || "Not connected"}</span>
        </div>
        {clients.length > 0 && (
          <>
            <div>
              <span>Indexers</span>
              <span>{ids.join(", ")}</span>
            </div>
            <div>
              <span>Quality</span>
              <span>1080p · Original audio</span>
            </div>
          </>
        )}
        <div>
          <span>Retention</span>
          <span>{policy.label}</span>
        </div>
      </div>
      <p role="status" className={error || waiting ? styles.error : styles.note}>
        {waiting
          ? "Crabber hasn’t reconnected yet. Check the server and try again."
          : saving
            ? "Applying settings and reconnecting…"
            : (error ?? (valid ? "All checks passed." : "Checking folders and connections…"))}
      </p>
      <div className={styles.actions}>
        <Button variant="ghost" disabled={saving} onClick={back}>
          Back
        </Button>
        {waiting ? (
          <Button onClick={reconnect}>Reconnect</Button>
        ) : error ? (
          <Button onClick={retry}>Check again</Button>
        ) : (
          <Button disabled={!valid} pending={saving} onClick={finish}>
            Finish setup
          </Button>
        )}
      </div>
    </>
  );
}
