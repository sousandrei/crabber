import { useQuery } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import { ShieldAlert } from "lucide-react";
import { useState } from "react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Tabs } from "../../components/Tabs/Tabs";
import styles from "./Administration.module.css";
import { Connections } from "./Connections";
import { Server } from "./Installation";
import type { PolicyDraft } from "./LibrarySettings";
import { LibrarySettings } from "./LibrarySettings";
import { settingsError, useSaveSettings } from "./SaveSettings";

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
  const [error, setError] = useState("");
  const { save, saving, disconnected } = useSaveSettings();
  async function saveLibrary(next: PolicyDraft) {
    setLibrary(next);
    setError("");
    try {
      await save(next);
    } catch (cause) {
      setError(settingsError(cause));
    } finally {
      setLibrary({});
    }
  }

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
  if (disconnected)
    return (
      <RequestError
        title="Settings saved. Reconnect to Crabber to continue."
        retry={() => location.reload()}
        pending={false}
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
                setDraft={saveLibrary}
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
                draft={{}}
                setDraft={save}
                saving={saving}
              />
            ),
          },
          { value: "server", label: "Server", content: <Server settings={data} /> },
        ]}
      />
      {error && <p role="alert">{error}</p>}
      {saving && Object.keys(library).length > 0 && <p role="status">Saving…</p>}
    </>
  );
}
