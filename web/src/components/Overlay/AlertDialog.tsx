import { AlertDialog as Base } from "@base-ui/react/alert-dialog";
import { useRef } from "react";
import { Button } from "../Button/Button";
import type { DialogProps } from "./Dialog";
import styles from "./Overlay.module.css";

type AlertDialogProps = Pick<DialogProps, "trigger" | "title" | "children"> & {
  description: string;
  confirmLabel: string;
  onConfirm: () => void;
};

export function AlertDialog({
  trigger,
  title,
  description,
  children,
  confirmLabel,
  onConfirm,
}: AlertDialogProps) {
  const cancel = useRef<HTMLButtonElement>(null);

  return (
    <Base.Root>
      <Base.Trigger render={trigger} />
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup className={styles.dialog} initialFocus={cancel}>
          <Base.Title className={styles.title}>{title}</Base.Title>
          <Base.Description className={styles.description}>{description}</Base.Description>
          <div className={styles.body}>{children}</div>
          <div className={styles.actions}>
            <Base.Close ref={cancel} render={<Button variant="secondary">Cancel</Button>} />
            <Base.Close
              onClick={onConfirm}
              render={<Button variant="danger">{confirmLabel}</Button>}
            />
          </div>
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}
