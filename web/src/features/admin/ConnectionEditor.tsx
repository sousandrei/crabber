import { Form } from "@base-ui/react/form";
import { type FormEvent, type ReactNode, useState } from "react";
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
  apply: (data: FormData) => string | undefined;
};

export function ConnectionEditor({ name, button, disabled, children, description, apply }: Props) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState("");
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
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
    const message = apply(data);
    if (message) {
      setError(message);
      return;
    }
    setOpen(false);
  }
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        setError("");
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
      <Form onSubmit={submit} className={styles.form}>
        {children}
        {error && <span role="alert">{error}</span>}
        <div className={styles.actions}>
          <DialogClose
            render={
              <Button type="button" variant="ghost">
                Cancel
              </Button>
            }
          />
          <Button type="submit">Apply</Button>
        </div>
      </Form>
    </Dialog>
  );
}
