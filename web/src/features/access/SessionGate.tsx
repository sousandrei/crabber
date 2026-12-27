import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import { Database, HardDrive, Settings } from "lucide-react";
import { type ReactNode, useState } from "react";
import { authenticated, setup } from "../../api/client";
import { SessionContext } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { SignIn } from "./SignIn";

const key = "crabber.session";

function createSession(token: string, username: string) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, staleTime: 30000 } },
  });
  function close() {
    if (sessionStorage.getItem(key) !== token) return;
    sessionStorage.removeItem(key);
    sessionStorage.removeItem("crabber.username");
    client.clear();
    location.replace("/");
  }
  const api = authenticated(token, close);
  async function signOut() {
    try {
      await api.access.signOut({}, { timeoutMs: 5000 });
    } catch {
      /* Always end local access even if the server is unreachable. */
    } finally {
      close();
    }
  }
  return { api, client, username, signOut };
}

function restore() {
  const token = sessionStorage.getItem(key);
  return token ? createSession(token, sessionStorage.getItem("crabber.username") ?? "User") : null;
}

function Verified({
  downloadsConfigured,
  session,
  children,
}: {
  downloadsConfigured: boolean;
  session: ReturnType<typeof createSession>;
  children: ReactNode;
}) {
  const identity = useQuery({
    queryKey: ["identity"],
    queryFn: ({ signal }) => session.api.access.getSession({}, { signal, timeoutMs: 10000 }),
  });
  if (identity.isPending) return <Loading />;
  if (identity.isError)
    return (
      <RequestError
        title="Can’t verify your session"
        retry={identity.refetch}
        pending={identity.isFetching}
      />
    );
  return (
    <SessionContext.Provider
      value={{ ...session, downloadsConfigured, administrator: identity.data.administrator }}
    >
      {children}
    </SessionContext.Provider>
  );
}

export function SessionGate({ children }: { children: ReactNode }) {
  const [session, setSession] = useState(restore);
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

  if (!session)
    return (
      <SignIn
        development={developmentAuth}
        onSession={(token, username) => {
          sessionStorage.setItem(key, token);
          sessionStorage.setItem("crabber.username", username);
          setSession(createSession(token, username));
        }}
      />
    );
  return (
    <QueryClientProvider client={session.client}>
      <Verified downloadsConfigured={status.data.torrents || status.data.usenet} session={session}>
        {children}
      </Verified>
    </QueryClientProvider>
  );
}
