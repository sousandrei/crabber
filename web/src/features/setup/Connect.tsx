import { Form } from "@base-ui/react/form";
import { Code, ConnectError } from "@connectrpc/connect";
import { ArrowRight, Server, UserRound } from "lucide-react";
import { type FormEvent, useState } from "react";
import { access, setup } from "../../api/client";
import { Button } from "../../components/Button/Button";
import { Disclosure } from "../../components/Expansion/Disclosure";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import { endpoint, read } from "../admin/ConnectionEditor";
import styles from "./Setup.module.css";
import { SetupPage } from "./SetupPage";

export function Connect({ configured }: { configured: boolean }) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [publicUrl, setPublicUrl] = useState("");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending) return;

    const data = new FormData(event.currentTarget);
    const url = read(data, "url") ?? "";
    const credentials = {
      username: read(data, "username") ?? "",
      password: String(data.get("password")),
    };
    if (
      !configured &&
      (!endpoint.safeParse(url).success || (publicUrl && !endpoint.safeParse(publicUrl).success))
    ) {
      setError("Enter a full HTTP or HTTPS address without credentials or query parameters.");
      return;
    }

    setError("");
    setPending(true);
    const options = { timeoutMs: 60000 };
    try {
      if (configured) await access.signIn(credentials, options);
      else
        await setup.connectJellyfin(
          { ...credentials, url, publicUrl: publicUrl.trim() || undefined },
          options,
        );
      await access.getSession({}, { timeoutMs: 10000 });
      location.replace("/");
    } catch (cause) {
      const code = ConnectError.from(cause).code;
      setError(
        code === Code.Unauthenticated
          ? "Check your administrator credentials and allow cookies for Crabber."
          : code === Code.FailedPrecondition
            ? "Check the Jellyfin address, administrator credentials and library access."
            : "Couldn’t reach the server. Check your connection and try again.",
      );
      setPending(false);
    }
  }

  return (
    <SetupPage
      step={1}
      title="Connect Jellyfin"
      description="Sign in with a Jellyfin administrator account to set up your shared library."
    >
      <Form className={styles.fields} method="post" onSubmit={submit}>
        {!configured && (
          <TextInput name="url" type="url" icon={Server} label="Jellyfin server URL" required />
        )}
        <TextInput
          name="username"
          label="Username"
          autoComplete="username"
          autoCapitalize="none"
          spellCheck={false}
          required
          icon={UserRound}
        />
        <PasswordInput name="password" label="Password" required autoComplete="current-password" />
        {!configured && (
          <Disclosure label="Use a different address for playback">
            <div className={styles.fields}>
              <p className={styles.note}>
                If your devices reach Jellyfin at a different address, enter it here for Watch
                links.
              </p>
              <TextInput
                name="publicUrl"
                type="url"
                label="Playback URL"
                value={publicUrl}
                onValueChange={setPublicUrl}
              />
            </div>
          </Disclosure>
        )}
        {error && <span role="alert">{error}</span>}
        <Button type="submit" pending={pending}>
          {pending ? "Connecting…" : "Connect and continue"}
          <ArrowRight aria-hidden />
        </Button>
      </Form>
    </SetupPage>
  );
}
