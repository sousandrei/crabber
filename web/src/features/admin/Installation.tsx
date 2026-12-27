import { useQuery } from "@tanstack/react-query";
import { HardDrive, Server as ServerIcon } from "lucide-react";
import { useSession } from "../../api/context";
import type { GetSettingsResponse } from "../../api/generated/crabber/v1/setup_pb";
import { Button } from "../../components/Button/Button";
import styles from "./Administration.module.css";
import { SectionHeading } from "./FieldHelp";
import { Source } from "./LibrarySettings";

export function Server({ settings }: { settings: GetSettingsResponse }) {
  const { api } = useSession();
  const system = useQuery({
    queryKey: ["system"],
    queryFn: ({ signal }) => api.system.getSystemInfo({}, { signal }),
  });
  return (
    <>
      <section className={styles.section}>
        <SectionHeading
          icon={ServerIcon}
          title="Crabber server"
          text="To change the address or port, update the YAML file or environment variables and restart Crabber."
        />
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
      </section>
      <section className={styles.section}>
        <SectionHeading
          icon={HardDrive}
          title="Storage"
          text="Change the shared torrent folder under Connections → Jellyfin. Jellyfin can see the same files at a different path. SABnzbd can use its own completed downloads folder."
        />
        <dl>
          <div className={styles.entry}>
            <dt>
              Shared media folder in Crabber
              <Source source={settings.managedBy["indexers.media"]} />
            </dt>
            <dd>{settings.media ?? "Not configured"}</dd>
          </div>
          {settings.jellyfinMedia && (
            <div className={styles.entry}>
              <dt>Same folder in Jellyfin</dt>
              <dd>{settings.jellyfinMedia}</dd>
            </div>
          )}
          {settings.usenetComplete && (
            <div className={styles.entry}>
              <dt>Completed Usenet downloads in Crabber</dt>
              <dd>{settings.usenetComplete}</dd>
            </div>
          )}
        </dl>
      </section>
    </>
  );
}
