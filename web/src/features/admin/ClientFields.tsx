import { useState } from "react";
import type { GetSettingsResponse } from "../../api/generated/crabber/v1/setup_pb";
import { Disclosure } from "../../components/Expansion/Disclosure";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import { Select } from "../../components/Select/Select";
import { read } from "./ConnectionEditor";
import styles from "./Connections.module.css";
import { FieldHelp } from "./FieldHelp";
import type { Draft } from "./SaveSettings";

type Client = "qbittorrent" | "sabnzbd";
const methods = [
  { value: "key", label: "API key" },
  { value: "login", label: "Username and password" },
] as const;

export function ClientFields({
  client,
  draft,
  settings,
}: {
  client: Client;
  draft: Draft;
  settings: GetSettingsResponse;
}) {
  const torrent = client === "qbittorrent";
  const clientName = torrent ? "qBittorrent" : "SABnzbd";
  const fields = draft[client];
  const [method, setMethod] = useState<"key" | "login">(
    draft.qbittorrent?.username && torrent ? "login" : "key",
  );
  const remote = fields ? fields.remote : torrent ? settings.torrentRemote : settings.usenetRemote;
  return (
    <>
      <FieldHelp
        title="Web UI URL"
        text={`Enter the address Crabber can use to reach ${clientName}, including the port. If you use Docker, localhost points to the Crabber container.`}
      >
        <TextInput
          name="url"
          type="url"
          label="Web UI URL"
          defaultValue={fields?.url}
          required
          hint={
            torrent ? "For example, http://localhost:8080" : "Include the port and any URL prefix."
          }
        />
      </FieldHelp>
      {torrent && (
        <Select label="Authentication" value={method} options={methods} onValueChange={setMethod} />
      )}
      {method === "login" ? (
        <>
          <TextInput
            name="username"
            label="Username"
            autoComplete="off"
            defaultValue={draft.qbittorrent?.username}
            required
          />
          <PasswordInput
            name="password"
            label="Password"
            autoComplete="new-password"
            defaultValue={draft.qbittorrent?.password}
            required
          />
        </>
      ) : (
        <FieldHelp
          title="API key"
          text={
            torrent
              ? "Use a key from qBittorrent’s Web UI or choose username and password to sign in instead."
              : "Use the full API key from SABnzbd. The NZB key only allows adding downloads."
          }
        >
          <PasswordInput
            name="key"
            label="API key"
            autoComplete="new-password"
            defaultValue={fields?.key}
            required
          />
        </FieldHelp>
      )}
      {!torrent && (
        <TextInput
          name="complete"
          label="Completed downloads folder"
          hint="Enter the path Crabber sees for finished SABnzbd downloads. Jellyfin needs access to it too."
          defaultValue={
            draft.sabnzbd?.complete ?? settings.usenetComplete ?? draft.media ?? settings.media
          }
          required
        />
      )}
      {remote ? (
        <TextInput
          name="remote"
          label={`Folder in ${clientName}`}
          hint="Use the path the client sees for the same files, for example /downloads."
          defaultValue={remote}
        />
      ) : (
        <Disclosure label="Use a different path on the client">
          <div className={styles.fields}>
            <TextInput
              name="remote"
              label={`Folder in ${clientName}`}
              hint="Use the path the client sees for the same files, for example /downloads."
            />
          </div>
        </Disclosure>
      )}
    </>
  );
}

export function clientChange(client: Client, data: FormData): Draft {
  const url = read(data, "url");
  const remote = read(data, "remote");
  const key = read(data, "key");
  if (client === "sabnzbd")
    return { sabnzbd: { url, key, remote, complete: read(data, "complete") } };
  const username = read(data, "username");
  const password = data.get("password");
  return {
    qbittorrent: {
      url,
      remote,
      key,
      username,
      password: typeof password === "string" ? password : undefined,
    },
  };
}
