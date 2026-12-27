import { useQuery } from "@tanstack/react-query";
import { Fragment, useState } from "react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { Switch } from "../../components/Choice/Switch";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import { Select } from "../../components/Select/Select";
import { FieldHelp } from "./FieldHelp";
import type { SourceDraft } from "./IndexerFields";

export function TorrentSite({ existing }: { existing?: SourceDraft }) {
  const { api } = useSession();
  const [chosen, setChosen] = useState(existing?.id ?? "");
  const [solver, setSolver] = useState(!!existing?.flaresolverr);
  const query = useQuery({
    queryKey: ["community"],
    queryFn: async ({ signal }) => {
      const cached = await api.setup.listIndexers({ supported: true }, { signal });
      if (cached.definitions.length) return cached.definitions;
      const refreshed = await api.setup.listIndexers(
        { supported: true, refresh: true },
        { signal },
      );
      if (!refreshed.definitions.length) throw new Error("Empty torrent catalog");
      return refreshed.definitions;
    },
    retry: false,
  });
  const definitions = query.data;
  if (!definitions)
    return query.isPending ? (
      <span role="status">Loading torrent sites…</span>
    ) : (
      <>
        <span role="alert">Couldn’t load torrent sites. Check Crabber’s internet connection.</span>
        <Button type="button" variant="secondary" onClick={() => query.refetch()}>
          Try again
        </Button>
      </>
    );
  const site = definitions.find((item) => item.id === chosen);
  const options = definitions
    .map((item) => ({ value: item.id, label: item.name }))
    .sort((a, b) => a.label.localeCompare(b.label));
  const login = site?.loginMethod;
  return (
    <>
      <FieldHelp
        title="Torrent site"
        text="Choose a site you use. Crabber loads this list from community-maintained definitions and only shows sites it supports. Private sites require an account."
      >
        <Select
          label="Torrent site"
          disabled={!!existing?.id}
          value={chosen}
          options={[{ value: "", label: "Choose a site", disabled: true }, ...options]}
          onValueChange={(value) => {
            setChosen(value);
            setSolver(false);
          }}
        />
      </FieldHelp>
      {chosen && !site && (
        <span role="alert">This site is no longer available in the catalog.</span>
      )}
      {site && (
        <Fragment key={chosen}>
          <input type="hidden" name="id" value={chosen} />
          <FieldHelp
            title="Site address"
            text={
              login
                ? "Enter the base address you use to sign in. Check the domain before entering your credentials."
                : "Leave this blank to use the address from the catalog. Only enter an address if your site uses a different domain."
            }
          >
            <TextInput
              name="url"
              label={login ? "Site address" : "Site address (optional)"}
              type="url"
              required={!!login}
              defaultValue={existing?.url}
            />
          </FieldHelp>
          {login === "get" && (
            <FieldHelp
              title="API key"
              text="Use the personal API key from your account on this torrent site."
            >
              <PasswordInput
                name="key"
                label="API key"
                autoComplete="new-password"
                defaultValue={existing?.key}
                required
              />
            </FieldHelp>
          )}
          {login === "cookie" && (
            <FieldHelp
              title="Session cookie"
              text="This site uses a signed-in session. Enter its cookie for your account. Treat it like a password and check the site address first."
            >
              <PasswordInput
                name="cookie"
                label="Session cookie"
                autoComplete="new-password"
                required
                defaultValue={existing?.cookie}
              />
            </FieldHelp>
          )}
          {(login === "form" || login === "post") && (
            <>
              <span>Use your account on {site.name}.</span>
              <TextInput
                name="username"
                label="Site username"
                required
                autoComplete="off"
                defaultValue={existing?.username}
              />
              <PasswordInput
                name="password"
                label="Site password"
                required
                autoComplete="new-password"
                defaultValue={existing?.password}
              />
            </>
          )}
          {login !== "get" && (
            <FieldHelp
              title="FlareSolverr"
              text="Leave this off unless this site needs browser verification. Connect your FlareSolverr service in Connections before saving."
            >
              <Switch
                label="Use FlareSolverr"
                name="solver"
                checked={solver}
                onCheckedChange={setSolver}
              />
            </FieldHelp>
          )}
        </Fragment>
      )}
    </>
  );
}
