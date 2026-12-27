import { Form } from "@base-ui/react/form";
import { Code, ConnectError } from "@connectrpc/connect";
import { useLingui } from "@lingui/react";
import { UserRound } from "lucide-react";
import { type CSSProperties, type FormEvent, useState } from "react";
import { access } from "../../api/client";
import { Button } from "../../components/Button/Button";
import { PasswordInput } from "../../components/Input/PasswordInput";
import { TextInput } from "../../components/Input/TextInput";
import styles from "./SignIn.module.css";

export function SignIn({
  development,
  blocked,
  onSession,
}: {
  development: boolean;
  blocked: boolean;
  onSession: () => Promise<void>;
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
      await access.signIn(
        { username, password: String(data.get("password")) },
        { timeoutMs: 15000 },
      );
      await onSession();
    } catch (cause) {
      setError(
        ConnectError.from(cause).code === Code.Unauthenticated
          ? i18n._("Check your username and password and try again.")
          : ConnectError.from(cause).code === Code.Unavailable
            ? i18n._("Jellyfin is unavailable. Try again in a moment.")
            : i18n._("Couldn’t sign in. Check your connection and try again."),
      );
    } finally {
      setPending(false);
    }
  }

  return (
    <main className={styles.page}>
      <title>Sign in · Crabber</title>
      <div
        className={styles.art}
        style={{ "--artwork": "url('/signin-background')" } as CSSProperties}
        aria-hidden="true"
      />
      <section className={styles.panel} aria-labelledby="welcome">
        <div className={styles.brand}>
          <img src="/crabber.svg" alt="" width="42" height="42" />
          Crabber
        </div>
        <Form className={styles.form} onSubmit={submit} method="post">
          <header>
            <h1 id="welcome">Welcome back</h1>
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
            autoCapitalize="none"
            spellCheck={false}
            icon={UserRound}
            required
          />
          <PasswordInput
            name="password"
            label={i18n._("Password")}
            autoComplete="current-password"
            required
          />
          {(error || blocked) && (
            <span role="alert">{error || "Allow cookies for Crabber to stay signed in."}</span>
          )}
          <Button type="submit" pending={pending}>
            {pending ? i18n._("Signing in…") : i18n._("Sign in")}
          </Button>
        </Form>
      </section>
    </main>
  );
}
