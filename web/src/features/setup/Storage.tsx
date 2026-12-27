import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { TextInput } from "../../components/Input/TextInput";
import type { ConnectionProps } from "../admin/Connections";
import { FieldHelp } from "../admin/FieldHelp";
import { Source } from "../admin/LibrarySettings";
import styles from "./Setup.module.css";

export function Storage({ settings, draft, setDraft }: ConnectionProps) {
  const { api } = useSession();
  const libraries = useQuery({
    queryKey: ["setup-libraries"],
    queryFn: ({ signal }) => api.access.listLibraries({}, { signal, timeoutMs: 10000 }),
  });
  const managed = settings.managedBy;
  return (
    <div className={styles.fields}>
      <FieldHelp
        title="Folder in Crabber"
        text="Choose the shared media folder. In Jellyfin, point Movies to library/movies and Shows to library/shows inside it. Downloads and library folders must support hard links."
      >
        <TextInput
          label="Media folder"
          name="media"
          value={draft.media ?? settings.media ?? ""}
          required
          readOnly={!!managed["indexers.media"]}
          onValueChange={(media) => setDraft({ ...draft, media })}
        />
      </FieldHelp>
      <Source source={managed["indexers.media"]} />
      {managed["jellyfin.paths"] ? (
        <Source source={managed["jellyfin.paths"]} />
      ) : (
        <FieldHelp
          title="Folder in Jellyfin"
          text="Leave blank if both services use the same path. If Crabber sees /data and Jellyfin sees /media, enter /media here."
        >
          <TextInput
            label="Jellyfin path (optional)"
            name="jellyfinMedia"
            value={draft.jellyfinMedia ?? settings.jellyfinMedia ?? ""}
            onValueChange={(jellyfinMedia) =>
              setDraft({ ...draft, jellyfinMedia: jellyfinMedia || undefined })
            }
          />
        </FieldHelp>
      )}
      {libraries.isError ? (
        <Button variant="secondary" onClick={() => libraries.refetch()}>
          Retry library lookup
        </Button>
      ) : libraries.isPending ? (
        <span role="status">Finding libraries…</span>
      ) : (
        <div className={styles.locations}>
          <strong>Jellyfin libraries</strong>
          {libraries.data.libraries.length === 0 && (
            <p className={styles.note}>No libraries found. Add a video library in Jellyfin.</p>
          )}
          {libraries.data.libraries.map((l) => (
            <div key={l.name}>
              <span>{l.name}</span>
              <span>{l.locations.join(", ")}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
