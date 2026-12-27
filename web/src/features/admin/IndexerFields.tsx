import { Fragment, useState } from "react";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import { Select } from "../../components/Select/Select";
import { read } from "./ConnectionEditor";
import { FieldHelp } from "./FieldHelp";
import { protocol } from "./protocol";
import type { Draft } from "./SaveSettings";
import { TorrentSite } from "./TorrentSite";

export const kinds = [
  {
    value: "nzbgeek",
    label: "NZBGeek (Usenet)",
    description:
      "Choose this if you have an NZBGeek account. Crabber uses it to find releases for SABnzbd.",
  },
  {
    value: "cardigann",
    label: "Browse torrent sites",
    description: "Pick a torrent site from the community list. qBittorrent handles the downloads.",
  },
  {
    value: "newznab",
    label: "Custom Usenet (Newznab)",
    description:
      "Use this if your Usenet indexer gave you a Newznab API address. SABnzbd handles the downloads.",
  },
  {
    value: "torznab",
    label: "Custom torrents (Torznab)",
    description:
      "Use this if your torrent indexer gave you a Torznab API address. qBittorrent handles the downloads.",
  },
] as const;
export type SourceDraft = NonNullable<Draft["sources"]>[number];

export function IndexerFields({
  existing,
  protocols,
}: {
  existing?: SourceDraft;
  protocols?: { torrent: boolean; usenet: boolean };
}) {
  const available = kinds.filter((k) => !protocols || protocols[protocol(k.value)]);
  const [kind, setKind] = useState(
    kinds.find((option) => option.value === existing?.kind)?.value ??
      available[0]?.value ??
      "nzbgeek",
  );
  const selected = kinds.find((option) => option.value === kind) ?? kinds[0];
  const geek = kind === "nzbgeek";
  return (
    <>
      <FieldHelp
        title="Source type"
        text={`Indexers find releases for your download client. ${selected.description}`}
      >
        <Select
          label="Source type"
          value={kind}
          options={available}
          disabled={!!existing}
          onValueChange={setKind}
        />
      </FieldHelp>
      <input name="kind" type="hidden" value={kind} />
      {kind === "cardigann" ? (
        <TorrentSite existing={existing} />
      ) : (
        <Fragment key={kind}>
          <FieldHelp
            title="Indexer ID"
            text="A short name Crabber uses to identify this source. Use letters, numbers, hyphens or underscores. Each source needs a unique ID, which stays fixed once added."
          >
            <TextInput
              name="id"
              label="Indexer ID"
              defaultValue={existing?.id ?? (geek ? "nzbgeek" : "")}
              readOnly={!!existing}
              required
              pattern={"[a-zA-Z0-9_\\-]+"}
            />
          </FieldHelp>
          {!geek && (
            <FieldHelp
              title="API address"
              text="Copy the API URL from your indexer’s settings, including the path. Enter the key separately and leave any query parameters out of the address."
            >
              <TextInput
                name="url"
                label="API address"
                type="url"
                required
                defaultValue={existing?.url}
              />
            </FieldHelp>
          )}
          <FieldHelp
            title="API key"
            text={
              geek
                ? "Copy the API key from your NZBGeek account. This lets Crabber search NZBGeek. SABnzbd has its own separate key."
                : "Use the key from this indexer’s account settings. Leave this blank if the indexer allows searches without a key."
            }
          >
            <PasswordInput
              name="key"
              label={geek ? "API key" : "API key (optional)"}
              required={geek}
              autoComplete="new-password"
              defaultValue={existing?.key}
            />
          </FieldHelp>
        </Fragment>
      )}
    </>
  );
}

export function indexerChange(data: FormData): SourceDraft {
  const password = data.get("password");
  return {
    kind: read(data, "kind"),
    id: read(data, "id")?.toLowerCase(),
    url: read(data, "url"),
    key: read(data, "key"),
    username: read(data, "username"),
    password: typeof password === "string" && password ? password : undefined,
    cookie: read(data, "cookie"),
    flaresolverr: data.has("solver"),
  };
}
