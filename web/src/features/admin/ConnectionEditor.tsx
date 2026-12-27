import { Form } from "@base-ui/react/form";
import { type FormEvent, type ReactNode, useRef, useState } from "react";
import { z } from "zod";
import { Button } from "../../components/Button/Button";
import { Dialog, DialogClose } from "../../components/Overlay/Dialog";
import styles from "./Connections.module.css";

export const endpoint = z.url({ protocol: /^https?$/ }).refine((value) => {
  if (!URL.canParse(value)) return false;
  const url = new URL(value);
  return !url.username && !url.password && !url.search && !url.hash;
});

export function read(data: FormData, key: string) {
  const value = data.get(key);
  return typeof value === "string" ? value.trim() || undefined : undefined;
}

type Props = {
  name: string;
  button: string;
  disabled: boolean;
  children: ReactNode;
  description?: string;
  test?: (data: FormData, signal: AbortSignal) => Promise<string | undefined>;
  apply: (data: FormData) => string | undefined;
};

export function ConnectionEditor({
  name,
  button,
  disabled,
  children,
  description,
  test,
  apply,
}: Props) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState("");
  const [tested, setTested] = useState<string>();
  const [testing, setTesting] = useState(false);
  const current = useRef<AbortController | null>(null);

  function reset() {
    current.current?.abort();
    current.current = null;
    setTesting(false);
    setTested(undefined);
    setError("");
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (testing) return;
    const form = event.currentTarget;
    const data = new FormData(form);
    for (const input of event.currentTarget.querySelectorAll<HTMLInputElement>("input[required]")) {
      if (!input.value.trim()) {
        input.focus();
        setError("Enter a value for each required field.");
        return;
      }
    }
    const url = read(data, "url");
    if (url && !endpoint.safeParse(url).success) {
      setError("Enter an HTTP or HTTPS address without credentials, a query or a fragment.");
      return;
    }
    // Also compare submitted values for custom controls that use hidden inputs.
    const values = JSON.stringify([...data]);
    if (test && tested !== values) {
      reset();
      const controller = new AbortController();
      current.current = controller;
      setTesting(true);
      const failure = await test(data, controller.signal);
      if (controller.signal.aborted) return;
      setTesting(false);
      if (values !== JSON.stringify([...new FormData(form)])) return;
      if (failure) setError(failure);
      else setTested(values);
      return;
    }

    const message = apply(data);
    if (message) {
      setError(message);
      return;
    }
    reset();
    setOpen(false);
  }
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        reset();
        setOpen(next);
      }}
      title={name}
      description={description}
      trigger={
        <Button
          variant="secondary"
          disabled={disabled}
          aria-label={button.includes(name) ? button : `${button} ${name}`}
        >
          {button}
        </Button>
      }
    >
      <Form onChange={reset} onSubmit={submit} className={styles.form}>
        {children}
        {tested && (
          <span role="status">Connection verified. Apply to add this change to your settings.</span>
        )}
        {error && <span role="alert">{error}</span>}
        <div className={styles.actions}>
          <DialogClose
            render={
              <Button type="button" variant="ghost">
                Cancel
              </Button>
            }
          />
          <Button type="submit" pending={testing}>
            {testing ? "Testing…" : test && !tested ? "Test connection" : "Apply"}
          </Button>
        </div>
      </Form>
    </Dialog>
  );
}
