import { Form } from "@base-ui/react/form";
import { type FormEvent, type ReactNode, useRef, useState } from "react";
import { z } from "zod";
import { Button } from "../../components/Button/Button";
import { Dialog, DialogClose } from "../../components/Overlay/Dialog";
import styles from "./Connections.module.css";

import { settingsError } from "./SaveSettings";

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
  children?: ReactNode;
  action?: "Save" | "Remove" | "Apply";
  description?: string;
  test?: (data: FormData, signal: AbortSignal) => Promise<string | undefined>;
  apply: (data: FormData) => string | void | Promise<void>;
};

export function ConnectionEditor({
  name,
  button,
  disabled,
  children,
  description,
  test,
  apply,
  action = "Save",
}: Props) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState("");
  const [tested, setTested] = useState<string>();
  const [saving, setSaving] = useState(false);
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
    if (testing || saving || disabled) return;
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

    setSaving(true);
    try {
      const message = await apply(data);
      if (message) {
        setError(message);
        return;
      }
      reset();
      setOpen(false);
    } catch (cause) {
      setError(settingsError(cause));
    } finally {
      setSaving(false);
    }
  }
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (saving) return;
        reset();
        setOpen(next);
      }}
      title={name}
      description={description}
      trigger={
        <Button
          variant={action === "Remove" ? "ghost" : "secondary"}
          disabled={disabled}
          aria-label={button.includes(name) ? button : `${button} ${name}`}
        >
          {button}
        </Button>
      }
    >
      <Form onChange={reset} onSubmit={submit} className={styles.form}>
        {children && (
          <div inert={saving} className={styles.inputs}>
            {children}
          </div>
        )}
        {tested && <span role="status">Connection verified.</span>}
        {error && <span role="alert">{error}</span>}
        <div className={styles.actions}>
          <DialogClose
            render={
              <Button type="button" variant="ghost" disabled={saving}>
                Cancel
              </Button>
            }
          />
          <Button
            type="submit"
            variant={action === "Remove" ? "danger" : "primary"}
            pending={testing || saving}
          >
            {saving
              ? "Saving…"
              : testing
                ? "Testing…"
                : test && !tested
                  ? "Test connection"
                  : action}
          </Button>
        </div>
      </Form>
    </Dialog>
  );
}
