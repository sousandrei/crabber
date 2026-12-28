import { Code, ConnectError } from "@connectrpc/connect";
import { QueryClient, QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import { Database, HardDrive } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { access, authenticated, setup } from "../../api/client";
import { SessionContext } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Connect } from "../setup/Connect";
import { Wizard } from "../setup/Wizard";
import { SignIn } from "./SignIn";

// Other tabs must discard cached data when the browser switches accounts.
const changeKey = "crabber.accountChanged";
function notifyTabs() {
  localStorage.setItem(changeKey, String(Date.now()));
}

function SignedIn({
  children,
  downloadsConfigured,
  adultEnabled,
  username,
  administrator,
}: {
  children: ReactNode;
  downloadsConfigured: boolean;
  adultEnabled: boolean;
  username: string;
  administrator: boolean;
}) {
  const gate = useQueryClient();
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
        value={{
          api,
          username,
          administrator,
          downloadsConfigured,
          adultEnabled,
          adult: false,
          updateSetup: (value) => gate.setQueryData(["setup"], value),
          signOut,
        }}
      >
        {children}
      </SessionContext.Provider>
    </QueryClientProvider>
  );
}

function Account({
  incomplete,
  downloadsConfigured,
  adultEnabled,
  children,
}: {
  incomplete: boolean;
  downloadsConfigured: boolean;
  adultEnabled: boolean;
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
  if (!identity.data && incomplete) return <Connect configured />;
  if (!identity.data)
    return (
      <SignIn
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
      adultEnabled={adultEnabled}
      downloadsConfigured={downloadsConfigured}
    >
      {incomplete ? <Wizard /> : children}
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
  const { databaseUnavailable, storageUnavailable, complete } = status.data;
  if (databaseUnavailable || storageUnavailable) {
    return (
      <main>
        <ContentState
          icon={databaseUnavailable ? Database : HardDrive}
          tone="error"
          title={databaseUnavailable ? "Database unavailable" : "Media storage unavailable"}
          description="Ask an administrator to restore access before continuing."
          action={
            <Button pending={status.isFetching} onClick={() => status.refetch()}>
              Check again
            </Button>
          }
        />
      </main>
    );
  }

  if (!complete && !status.data.jellyfinConfigured) return <Connect configured={false} />;

  return (
    <Account
      incomplete={!complete}
      adultEnabled={status.data.adultEnabled}
      downloadsConfigured={status.data.torrents || status.data.usenet}
    >
      {children}
    </Account>
  );
}
