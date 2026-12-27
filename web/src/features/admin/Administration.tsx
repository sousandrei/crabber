import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ShieldAlert } from "lucide-react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Tabs } from "../../components/Tabs/Tabs";
import styles from "./Administration.module.css";
import { Connections, Server } from "./Installation";
import { LibrarySettings } from "./LibrarySettings";

export function Administration() {
  return (
    <div className={styles.page}>
      <h1>Administration</h1>
      <Settings />
    </div>
  );
}

function Settings() {
  const { administrator, api } = useSession();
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
    <Tabs
      label="Administration"
      items={[
        {
          value: "library",
          label: "Library",
          keepMounted: true,
          content: <LibrarySettings setup={setup} managed={data.managedBy} />,
        },
        {
          value: "connections",
          label: "Connections",
          content: <Connections setup={setup} tmdb={data.tmdbConfigured} />,
        },
        { value: "server", label: "Server", content: <Server settings={data} /> },
      ]}
    />
  );
}
