import { Cable } from "lucide-react";
import type {
  GetSettingsResponse,
  GetSetupResponse,
} from "../../api/generated/crabber/v1/setup_pb";
import { Button } from "../../components/Button/Button";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import layout from "./Administration.module.css";
import { ClientFields, clientChange } from "./ClientFields";
import { ConnectionEditor, read } from "./ConnectionEditor";
import { Row } from "./ConnectionRow";
import styles from "./Connections.module.css";
import { FieldHelp, SectionHeading } from "./FieldHelp";
import { Indexers } from "./Indexers";
import { Source } from "./LibrarySettings";
import type { Draft } from "./SaveSettings";

export type ConnectionProps = {
  setup: GetSetupResponse;
  settings: GetSettingsResponse;
  draft: Draft;
  setDraft: (value: Draft) => void;
  saving: boolean;
  clientHeading?: "h2" | "h3";
};
export function Connections(props: ConnectionProps) {
  const { setup, settings, draft, setDraft, saving } = props;
  const managed = settings.managedBy;
  function change(patch: Draft) {
    setDraft({ ...draft, ...patch });
    return undefined;
  }
  const root = draft.media ?? settings.media;
  return (
    <>
      <section className={layout.section}>
        <SectionHeading
          icon={Cable}
          title="Media services"
          text="Jellyfin plays your media. qBittorrent downloads torrents and SABnzbd handles Usenet. An optional TMDB key adds trending and upcoming titles to Discover."
        />
        <Row
          name="Jellyfin"
          configured={setup.jellyfinConfigured}
          changed={!!draft.media || !!draft.jellyfinMedia}
          detail={root ? `Shared media folder · ${root}` : undefined}
          lock={managed["indexers.media"] && managed["jellyfin.paths"]}
        >
          <ConnectionEditor
            name="Media folders"
            button="Edit"
            disabled={saving}
            apply={(data) => {
              const media = read(data, "media"),
                jellyfinMedia = read(data, "jellyfinMedia");
              if (!media) return "Enter the media folder.";
              const next = { ...draft };
              if (media !== settings.media) next.media = media;
              else delete next.media;
              if (
                jellyfinMedia &&
                (jellyfinMedia !== settings.jellyfinMedia || media !== settings.media)
              )
                next.jellyfinMedia = jellyfinMedia;
              else delete next.jellyfinMedia;
              setDraft(next);
              return undefined;
            }}
          >
            <FieldHelp
              title="Shared folder in Crabber"
              text="Crabber saves torrents here. Enter the full path Crabber sees, for example /data/media. Jellyfin needs access to the same files."
            >
              <TextInput
                name="media"
                label="Crabber path"
                required
                readOnly={!!managed["indexers.media"]}
                defaultValue={root}
              />
            </FieldHelp>
            <Source source={managed["indexers.media"]} />
            {!managed["jellyfin.paths"] ? (
              <FieldHelp
                title="Same folder in Jellyfin"
                text={
                  settings.jellyfinMedia
                    ? "Enter the path Jellyfin sees for this folder."
                    : "Leave blank if the paths match. If Jellyfin sees /data/media as /movies, enter /movies."
                }
              >
                <TextInput
                  name="jellyfinMedia"
                  label={settings.jellyfinMedia ? "Jellyfin path" : "Jellyfin path (optional)"}
                  required={!!settings.jellyfinMedia}
                  defaultValue={draft.jellyfinMedia ?? settings.jellyfinMedia}
                />
              </FieldHelp>
            ) : (
              <Source source={managed["jellyfin.paths"]} />
            )}
          </ConnectionEditor>
        </Row>
        <Clients {...props} />
        <Row
          name="TMDB"
          detail={draft.tmdbKey === "" ? "Key will be removed" : undefined}
          configured={settings.tmdbConfigured}
          changed={draft.tmdbKey !== undefined}
          lock={managed["tmdb.key"]}
        >
          <div className={styles.actions}>
            {settings.tmdbConfigured && draft.tmdbKey !== "" && (
              <Button disabled={saving} variant="ghost" onClick={() => change({ tmdbKey: "" })}>
                Remove key
              </Button>
            )}
            <ConnectionEditor
              name="TMDB"
              button={settings.tmdbConfigured || draft.tmdbKey ? "Edit" : "Connect"}
              disabled={saving}
              apply={(data) => change({ tmdbKey: read(data, "key") })}
            >
              <FieldHelp
                title="TMDB v3 API key"
                text="Use your personal key from The Movie Database to add trending and upcoming titles to Discover."
              >
                <PasswordInput
                  name="key"
                  label="TMDB v3 API key"
                  autoComplete="new-password"
                  defaultValue={draft.tmdbKey}
                  pattern="[a-zA-Z0-9]+"
                  required
                />
              </FieldHelp>
            </ConnectionEditor>
          </div>
        </Row>
      </section>
      <section className={layout.section}>
        <Sources {...props} />
      </section>
    </>
  );
}
export function Clients({
  setup,
  settings,
  draft,
  setDraft,
  saving,
  clientHeading,
}: ConnectionProps) {
  const managed = settings.managedBy;
  return (
    <>
      {(["qbittorrent", "sabnzbd"] as const).map((client) => {
        const torrent = client === "qbittorrent";
        const name = torrent ? "qBittorrent" : "SABnzbd";
        const configured = torrent ? setup.torrents : setup.usenet;
        return (
          <Row
            key={client}
            heading={clientHeading}
            name={name}
            detail={torrent ? "Torrents" : "Usenet"}
            configured={configured}
            changed={!!draft[client]}
            lock={managed[client]}
          >
            <div className={styles.actions}>
              {draft[client] && !configured && (
                <Button
                  variant="ghost"
                  disabled={saving}
                  onClick={() => {
                    const next = { ...draft };
                    delete next[client];
                    setDraft(next);
                  }}
                >
                  Remove
                </Button>
              )}
              <ConnectionEditor
                name={name}
                button={configured || draft[client] ? "Edit" : "Connect"}
                disabled={saving}
                description={
                  configured
                    ? "Enter the address and credentials again to replace this connection."
                    : undefined
                }
                apply={(data) => {
                  setDraft({ ...draft, ...clientChange(client, data) });
                  return undefined;
                }}
              >
                <ClientFields client={client} settings={settings} draft={draft} />
              </ConnectionEditor>
            </div>
          </Row>
        );
      })}
    </>
  );
}

export function Sources(
  props: ConnectionProps & { protocols?: { torrent: boolean; usenet: boolean } },
) {
  const { settings, draft, setDraft, saving, protocols } = props;
  const managed = settings.managedBy;
  const solver =
    !protocols ||
    settings.flaresolverrConfigured ||
    draft.flaresolverrUrl ||
    settings.solverSources.length > 0 ||
    draft.sources?.some((s) => s.flaresolverr);
  return (
    <>
      <Indexers {...props} />
      {solver && (
        <Row
          name="FlareSolverr"
          configured={settings.flaresolverrConfigured}
          changed={!!draft.flaresolverrUrl}
          lock={managed["indexers.flaresolverr"]}
        >
          <ConnectionEditor
            name="FlareSolverr"
            button={settings.flaresolverrConfigured || draft.flaresolverrUrl ? "Edit" : "Connect"}
            disabled={saving}
            apply={(data) => {
              setDraft({ ...draft, flaresolverrUrl: read(data, "url") });
              return undefined;
            }}
          >
            <FieldHelp
              title="FlareSolverr URL"
              text="Enter the address Crabber uses to reach your FlareSolverr service, including the port."
            >
              <TextInput
                name="url"
                type="url"
                label="FlareSolverr URL"
                defaultValue={draft.flaresolverrUrl}
                required
              />
            </FieldHelp>
          </ConnectionEditor>
        </Row>
      )}
    </>
  );
}
