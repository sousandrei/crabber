import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Fragment, useState } from "react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { Switch } from "../../components/Choice/Switch";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import { Select } from "../../components/Select/Select";
import { read } from "./ConnectionEditor";
import type { Draft } from "./SaveSettings";

export const kinds = [
  { value: "nzbgeek", label: "NZBGeek" },
  { value: "newznab", label: "Newznab" },
  { value: "torznab", label: "Torznab" },
  { value: "cardigann", label: "Community (Cardigann)" },
] as const;
export type SourceDraft = NonNullable<Draft["sources"]>[number];

function Community({ id, onChoose }: { id?: string; onChoose: (id: string) => void }) {
  const { api } = useSession();
  const [chosen, setChosen] = useState(id ?? "");
  const cache = useQueryClient();
  const refresh = useMutation({
    mutationFn: () => api.setup.listIndexers({ supported: true, refresh: true }),
    onSuccess: (data) => cache.setQueryData(["community"], data),
  });
  const query = useQuery({
    queryKey: ["community"],
    queryFn: ({ signal }) => api.setup.listIndexers({ supported: true }, { signal }),
  });
  const definitions = query.data?.definitions ?? [];
  const definition = definitions.find((item) => item.id === chosen);
  const options = definitions
    .map((item) => ({ value: item.id, label: item.name }))
    .sort((a, b) => a.label.localeCompare(b.label));
  return (
    <>
      {id ? (
        <input name="id" type="hidden" value={id} />
      ) : (
        <Select
          name="id"
          label="Community indexer"
          value={chosen}
          options={[{ value: "", label: "Choose an indexer", disabled: true }, ...options]}
          onValueChange={(value) => {
            setChosen(value);
            onChoose(value);
          }}
        />
      )}
      {query.isPending ? (
        <span role="status">Loading community indexers…</span>
      ) : (
        !definition &&
        options.length === 0 && (
          <>
            {(refresh.isError || refresh.data?.refreshFailed) && (
              <span role="alert">
                Couldn’t load the catalog. Check the server connection and retry.
              </span>
            )}
            <Button
              type="button"
              variant="secondary"
              pending={refresh.isPending}
              onClick={() => refresh.mutate()}
            >
              Load community catalog
            </Button>
          </>
        )
      )}
      {definition?.loginMethod && <span>Sign-in method · {definition.loginMethod}</span>}
    </>
  );
}

export function IndexerFields({ existing }: { existing?: SourceDraft }) {
  const [kind, setKind] = useState(
    kinds.find((option) => option.value === existing?.kind)?.value ?? "nzbgeek",
  );
  const community = kind === "cardigann";
  const geek = kind === "nzbgeek";
  const [definition, setDefinition] = useState(existing?.id ?? "");
  const [solver, setSolver] = useState(!!existing?.flaresolverr);
  return (
    <>
      <Select
        label="Type"
        value={kind}
        options={kinds}
        disabled={!!existing}
        onValueChange={setKind}
      />
      <input name="kind" type="hidden" value={kind} />
      {community ? (
        <Community
          id={existing?.id}
          onChoose={(id) => {
            setDefinition(id);
            setSolver(false);
          }}
        />
      ) : (
        <TextInput
          key={`id-${kind}`}
          name="id"
          label="Indexer ID"
          defaultValue={existing?.id ?? (geek ? "nzbgeek" : "")}
          readOnly={!!existing}
          required
          pattern={"[a-zA-Z0-9_\\-]+"}
        />
      )}
      <Fragment key={`${kind}-${definition}`}>
        {!geek && (
          <TextInput
            name="url"
            label="Indexer URL"
            type="url"
            defaultValue={existing?.url}
            required={!community}
            hint={
              community
                ? "Required for private sites. Leave blank for the default public site."
                : undefined
            }
          />
        )}
        <PasswordInput
          name="key"
          label={geek ? "API key" : "API key (optional)"}
          required={geek}
          autoComplete="new-password"
          defaultValue={existing?.key}
        />
        {community && (
          <>
            <TextInput
              name="username"
              label="Username (optional)"
              defaultValue={existing?.username}
            />
            <PasswordInput
              name="password"
              label="Password (optional)"
              autoComplete="new-password"
              defaultValue={existing?.password}
            />
            <PasswordInput
              name="cookie"
              label="Cookie (optional)"
              autoComplete="new-password"
              defaultValue={existing?.cookie}
            />
            <Switch
              label="Use FlareSolverr"
              checked={solver}
              onCheckedChange={setSolver}
              name="solver"
            />
          </>
        )}
      </Fragment>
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
