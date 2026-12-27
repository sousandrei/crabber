import { Form } from "@base-ui/react/form";
import { Code, ConnectError } from "@connectrpc/connect";
import { useLingui } from "@lingui/react";
import { UserRound } from "lucide-react";
import { type FormEvent, useState } from "react";
import { access } from "../../api/client";
import { Button } from "../../components/Button/Button";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import styles from "./SignIn.module.css";

export function SignIn({
  development,
  onSession,
}: {
  development: boolean;
  onSession: (token: string, username: string) => void;
}) {
  const { i18n } = useLingui();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending) return;
    const data = new FormData(event.currentTarget);
    const username = String(data.get("username")).trim();
    setPending(true);
    setError("");

    try {
      const result = await access.signIn(
        { username, password: String(data.get("password")) },
        { timeoutMs: 15000 },
      );
      onSession(result.session, username);
    } catch (cause) {
      setError(
        ConnectError.from(cause).code === Code.Unauthenticated
          ? i18n._("Check your username and password and try again.")
          : i18n._("Couldn’t sign in. Check your connection and try again."),
      );
    } finally {
      setPending(false);
    }
  }

  return (
    <main className={styles.page}>
      <Form className={styles.form} onSubmit={submit}>
        <header>
          <img src="/crabber.svg" alt="" width="58" height="58" />
          <h1>Crabber</h1>
          <p>
            {development
              ? i18n._("Sign in with a development account.")
              : i18n._("Sign in with your Jellyfin account.")}
          </p>
        </header>
        <TextInput
          name="username"
          label={i18n._("Username")}
          autoComplete="username"
          icon={UserRound}
          required
        />
        <PasswordInput
          name="password"
          label={i18n._("Password")}
          autoComplete="current-password"
          required
        />
        {error && <span role="alert">{error}</span>}
        <Button type="submit" pending={pending}>
          {pending ? i18n._("Signing in…") : i18n._("Sign in")}
        </Button>
      </Form>
    </main>
  );
}
