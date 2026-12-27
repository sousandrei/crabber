import { useQuery } from "@tanstack/react-query";
import { Cable, HardDrive, Search, Server as ServerIcon } from "lucide-react";
import { useSession } from "../../api/context";
import type {
  GetSettingsResponse,
  GetSetupResponse,
} from "../../api/generated/crabber/v1/setup_pb";
import { Badge } from "../../components/Badge/Badge";
import { Button } from "../../components/Button/Button";
import styles from "./Administration.module.css";
import { Source } from "./LibrarySettings";

function Integration({
  name,
  configured,
  detail,
}: {
  name: string;
  configured: boolean;
  detail?: string;
}) {
  return (
    <div className={styles.entry}>
      <dt>
        {name}
        {detail && <p>{detail}</p>}
      </dt>
      <dd>
        <Badge tone={configured ? "success" : "neutral"}>
          {configured ? "Configured" : "Not configured"}
        </Badge>
      </dd>
    </div>
  );
}

export function Connections({ setup, tmdb }: { setup: GetSetupResponse; tmdb: boolean }) {
  const { api } = useSession();
  const sources = useQuery({
    queryKey: ["indexers"],
    queryFn: ({ signal }) => api.setup.listIndexers({}, { signal }),
  });
  return (
    <>
      <section className={styles.section}>
        <h2>
          <Cable aria-hidden />
          Media services
        </h2>
        <dl>
          <Integration
            name="Jellyfin"
            configured={setup.jellyfinConfigured}
            detail={
              setup.jellyfinConfigured
                ? setup.serviceAccountReady
                  ? "Service account ready"
                  : "Service account missing"
                : "Sign-in, library and playback"
            }
          />
          <Integration name="qBittorrent" configured={setup.torrents} detail="Torrent downloads" />
          <Integration name="SABnzbd" configured={setup.usenet} detail="Usenet downloads" />
          <Integration name="TMDB" configured={tmdb} detail="Additional Discover collections" />
        </dl>
      </section>
      <section className={styles.section}>
        <h2>
          <Search aria-hidden />
          Indexers
        </h2>
        {sources.data ? (
          <dl>
            <div className={styles.entry}>
              <dt>Sources</dt>
              <dd>{sources.data.configuredIds.join(", ") || "None configured"}</dd>
            </div>
            <Integration name="FlareSolverr" configured={sources.data.flaresolverrConfigured} />
          </dl>
        ) : sources.isPending ? (
          <p role="status">Loading indexers…</p>
        ) : (
          <div className={styles.entry}>
            Can’t load indexers
            <Button variant="secondary" onClick={() => sources.refetch()}>
              Try again
            </Button>
          </div>
        )}
      </section>
    </>
  );
}

export function Server({ settings }: { settings: GetSettingsResponse }) {
  const { api } = useSession();
  const system = useQuery({
    queryKey: ["system"],
    queryFn: ({ signal }) => api.system.getSystemInfo({}, { signal }),
  });
  return (
    <>
      <section className={styles.section}>
        <h2>
          <ServerIcon aria-hidden />
          Crabber server
        </h2>
        <dl>
          <div className={styles.entry}>
            <dt>Version</dt>
            <dd>
              {system.isError ? (
                <Button variant="ghost" onClick={() => system.refetch()}>
                  Retry version check
                </Button>
              ) : (
                (system.data?.info?.version ?? "Loading…")
              )}
            </dd>
          </div>
          <div className={styles.entry}>
            <dt>
              Listen address
              <Source source={settings.managedBy["server.host"]} />
            </dt>
            <dd>{settings.host}</dd>
          </div>
          <div className={styles.entry}>
            <dt>
              Port
              <Source source={settings.managedBy["server.port"]} />
            </dt>
            <dd>{settings.port}</dd>
          </div>
        </dl>
        <p>
          To change the address or port, update the YAML file or environment variables and restart
          Crabber.
        </p>
      </section>
      <section className={styles.section}>
        <h2>
          <HardDrive aria-hidden />
          Storage
        </h2>
        <dl>
          <div className={styles.entry}>
            <dt>
              Media folder
              <Source source={settings.managedBy["indexers.media"]} />
            </dt>
            <dd>{settings.media ?? "Not configured"}</dd>
          </div>
        </dl>
      </section>
    </>
  );
}
