import { Cable, Search } from "lucide-react";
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
import { Indexers } from "./Indexers";
import { Source } from "./LibrarySettings";
import type { Draft } from "./SaveSettings";

export type ConnectionProps = {
  setup: GetSetupResponse;
  settings: GetSettingsResponse;
  draft: Draft;
  setDraft: (value: Draft) => void;
  saving: boolean;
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
        <h2>
          <Cable aria-hidden />
          Media services
        </h2>
        <Row
          name="Jellyfin"
          configured={setup.jellyfinConfigured}
          changed={!!draft.media || !!draft.jellyfinMedia}
          detail={
            root ? `Shared media folder · ${root}` : "Set the folder Crabber shares with Jellyfin."
          }
          lock={managed["indexers.media"] && managed["jellyfin.paths"]}
        >
          <ConnectionEditor
            name="Media folders"
            button="Edit"
            disabled={saving}
            description="Crabber sends downloads to a shared folder. Jellyfin reads the same files there."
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
            <TextInput
              name="media"
              label="Shared folder in Crabber"
              hint="Enter the full path Crabber sees, for example /data/media. This is the destination for torrents."
              required
              readOnly={!!managed["indexers.media"]}
              defaultValue={root}
            />
            <Source source={managed["indexers.media"]} />
            {!managed["jellyfin.paths"] ? (
              <TextInput
                name="jellyfinMedia"
                label="Same folder in Jellyfin"
                hint={
                  settings.jellyfinMedia
                    ? "Enter the path Jellyfin sees for this folder."
                    : "Leave blank if the paths match. If Jellyfin sees /data/media as /movies, enter /movies."
                }
                required={!!settings.jellyfinMedia}
                defaultValue={draft.jellyfinMedia ?? settings.jellyfinMedia}
              />
            ) : (
              <Source source={managed["jellyfin.paths"]} />
            )}
          </ConnectionEditor>
        </Row>
        {(["qbittorrent", "sabnzbd"] as const).map((client) => {
          const torrent = client === "qbittorrent";
          const name = torrent ? "qBittorrent" : "SABnzbd";
          const configured = torrent ? setup.torrents : setup.usenet;
          return (
            <Row
              key={client}
              name={name}
              configured={configured}
              changed={!!draft[client]}
              detail={torrent ? "Torrent downloads" : "Usenet downloads"}
              lock={managed[client]}
            >
              <ConnectionEditor
                name={name}
                button={configured || draft[client] ? "Edit" : "Connect"}
                disabled={saving}
                description={
                  configured
                    ? "Enter the address and credentials again to replace this connection."
                    : undefined
                }
                apply={(data) => change(clientChange(client, data))}
              >
                <ClientFields client={client} settings={settings} draft={draft} />
              </ConnectionEditor>
            </Row>
          );
        })}
        <Row
          name="TMDB"
          detail={draft.tmdbKey === "" ? "Key will be removed" : "Additional Discover collections"}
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
              <PasswordInput
                name="key"
                label="TMDB v3 API key"
                hint="Use your personal key from The Movie Database to add trending and upcoming titles to Discover."
                autoComplete="new-password"
                defaultValue={draft.tmdbKey}
                pattern="[a-zA-Z0-9]+"
                required
              />
            </ConnectionEditor>
          </div>
        </Row>
      </section>
      <section className={layout.section}>
        <h2>
          <Search aria-hidden />
          Indexers
        </h2>
        <Indexers {...props} />
        <Row
          name="FlareSolverr"
          detail="Optional browser verification for torrent sites"
          configured={settings.flaresolverrConfigured}
          changed={!!draft.flaresolverrUrl}
          lock={managed["indexers.flaresolverr"]}
        >
          <ConnectionEditor
            name="FlareSolverr"
            button={settings.flaresolverrConfigured || draft.flaresolverrUrl ? "Edit" : "Connect"}
            disabled={saving}
            apply={(data) => change({ flaresolverrUrl: read(data, "url") })}
          >
            <TextInput
              name="url"
              type="url"
              label="FlareSolverr URL"
              hint="Enter the address Crabber uses to reach your FlareSolverr service, including the port."
              defaultValue={draft.flaresolverrUrl}
              required
            />
          </ConnectionEditor>
        </Row>
      </section>
    </>
  );
}
