import { Code, ConnectError } from "@connectrpc/connect";
import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import { Database, HardDrive, Settings } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { access, authenticated, setup } from "../../api/client";
import { SessionContext } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { SignIn } from "./SignIn";

// Other tabs must discard cached data when the browser switches accounts.
const changeKey = "crabber.accountChanged";
function notifyTabs() {
  localStorage.setItem(changeKey, String(Date.now()));
}

function SignedIn({
  children,
  downloadsConfigured,
  username,
  administrator,
}: {
  children: ReactNode;
  downloadsConfigured: boolean;
  username: string;
  administrator: boolean;
}) {
  const [failed, setFailed] = useState(false);
  const [client] = useState(
    () =>
      new QueryClient({
        defaultOptions: { queries: { retry: false, staleTime: 30000 } },
      }),
  );
  const [api] = useState(() => authenticated(() => location.reload()));

  async function signOut() {
    try {
      await api.access.signOut({}, { timeoutMs: 5000 });
    } catch {
      setFailed(true);
      return;
    }
    client.clear();
    notifyTabs();
    location.replace("/");
  }

  if (failed) return <RequestError title="Couldn’t sign out" retry={signOut} pending={false} />;
  return (
    <QueryClientProvider client={client}>
      <SessionContext.Provider
        value={{ api, username, administrator, downloadsConfigured, signOut }}
      >
        {children}
      </SessionContext.Provider>
    </QueryClientProvider>
  );
}

function Account({
  development,
  downloadsConfigured,
  children,
}: {
  development: boolean;
  downloadsConfigured: boolean;
  children: ReactNode;
}) {
  const identity = useQuery({
    queryKey: ["identity"],
    queryFn: async ({ signal }) => {
      try {
        return await access.getSession({}, { signal, timeoutMs: 10000 });
      } catch (error) {
        if (ConnectError.from(error).code === Code.Unauthenticated) return null;
        throw error;
      }
    },
  });
  const [blocked, setBlocked] = useState(false);
  useEffect(() => {
    function changed(event: StorageEvent) {
      if (event.key === changeKey) location.reload();
    }
    window.addEventListener("storage", changed);
    return () => window.removeEventListener("storage", changed);
  }, []);

  if (identity.isPending) return <Loading />;
  if (identity.isError)
    return (
      <RequestError
        title="Can’t verify your session"
        retry={identity.refetch}
        pending={identity.isFetching}
      />
    );
  if (!identity.data)
    return (
      <SignIn
        development={development}
        blocked={blocked}
        onSession={async () => {
          const result = await identity.refetch();
          if (result.data) notifyTabs();
          else if (result.data === null) setBlocked(true);
        }}
      />
    );
  return (
    <SignedIn
      key={identity.data.userId}
      username={identity.data.username}
      administrator={identity.data.administrator}
      downloadsConfigured={downloadsConfigured}
    >
      {children}
    </SignedIn>
  );
}

export function SessionGate({ children }: { children: ReactNode }) {
  const status = useQuery({
    queryKey: ["setup"],
    queryFn: ({ signal }) => setup.getSetup({}, { signal, timeoutMs: 10000 }),
  });

  if (status.isPending) return <Loading />;
  if (status.isError)
    return (
      <RequestError
        title="Can’t reach Crabber"
        pending={status.isFetching}
        retry={status.refetch}
      />
    );
  const { databaseUnavailable, storageUnavailable, complete, developmentAuth } = status.data;
  if (databaseUnavailable || storageUnavailable || !complete) {
    const critical = databaseUnavailable || storageUnavailable;
    return (
      <main>
        <ContentState
          icon={databaseUnavailable ? Database : storageUnavailable ? HardDrive : Settings}
          tone={critical ? "error" : "empty"}
          title={
            databaseUnavailable
              ? "Database unavailable"
              : storageUnavailable
                ? "Media storage unavailable"
                : "Setup required"
          }
          description={
            critical
              ? "Ask an administrator to restore access before continuing."
              : "Connect Jellyfin, a download client and an indexer before signing in."
          }
          action={
            <Button pending={status.isFetching} onClick={() => status.refetch()}>
              Check again
            </Button>
          }
        />
      </main>
    );
  }

  return (
    <Account
      development={developmentAuth}
      downloadsConfigured={status.data.torrents || status.data.usenet}
    >
      {children}
    </Account>
  );
}
