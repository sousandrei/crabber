import { useQuery } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import { ShieldAlert } from "lucide-react";
import { useMemo, useState } from "react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Tabs } from "../../components/Tabs/Tabs";
import styles from "./Administration.module.css";
import { Connections } from "./Connections";
import { Server } from "./Installation";
import type { PolicyDraft } from "./LibrarySettings";
import { LibrarySettings } from "./LibrarySettings";
import { type Draft, SaveSettings } from "./SaveSettings";

export function Administration() {
  return (
    <div className={styles.page}>
      <h1>Administration</h1>
      <Settings />
    </div>
  );
}

function Settings() {
  const { tab } = useSearch({ from: "/settings" });
  const { administrator, api } = useSession();
  const [library, setLibrary] = useState<PolicyDraft>({});
  const [connections, setConnections] = useState<Draft>({});
  const [saving, setSaving] = useState(false);
  const draft = useMemo(() => ({ ...library, ...connections }), [library, connections]);
  const settings = useQuery({
    queryKey: ["settings"],
    enabled: administrator,
    queryFn: ({ signal }) => api.setup.getSettings({}, { signal, timeoutMs: 10000 }),
  });
  if (!administrator)
    return (
      <ContentState
        icon={ShieldAlert}
        title="Administrator access required"
        description="Sign in with a Jellyfin administrator account to manage Crabber."
        action={<Link to="/">Back to Discover</Link>}
      />
    );
  if (settings.isPending) return <Loading />;
  const data = settings.data;
  if (!data?.setup)
    return (
      <RequestError
        title="Can’t load settings"
        retry={settings.refetch}
        pending={settings.isFetching}
      />
    );
  const setup = data.setup;
  return (
    <>
      <Tabs
        defaultValue={tab}
        label="Administration"
        items={[
          {
            value: "library",
            label: "Library",
            keepMounted: true,
            content: (
              <LibrarySettings
                setup={setup}
                managed={data.managedBy}
                draft={library}
                setDraft={setLibrary}
                saving={saving}
              />
            ),
          },
          {
            value: "connections",
            label: "Connections",
            content: (
              <Connections
                setup={setup}
                settings={data}
                draft={connections}
                setDraft={setConnections}
                saving={saving}
              />
            ),
          },
          { value: "server", label: "Server", content: <Server settings={data} /> },
        ]}
      />
      {setup.developmentAuth && (
        <p className={styles.note}>Development preview · Changes can’t be saved.</p>
      )}
      {Object.keys(draft).length > 0 && (
        <SaveSettings
          draft={draft}
          preview={setup.developmentAuth}
          saving={saving}
          setSaving={setSaving}
          discard={() => {
            setLibrary({});
            setConnections({});
          }}
        />
      )}
    </>
  );
}
