import { AlertDialog as Base } from "@base-ui/react/alert-dialog";
import { useRef } from "react";
import { Button } from "../Button/Button";
import type { DialogProps } from "./Dialog";
import styles from "./Overlay.module.css";

type AlertDialogProps = Pick<DialogProps, "title" | "children"> & {
  trigger?: DialogProps["trigger"];
  onDismiss?: () => void;
  confirmDisabled?: boolean;
  description: string;
  confirmLabel: string;
  onConfirm: () => void;
};

export function AlertDialog({
  trigger,
  onDismiss,
  confirmDisabled,
  title,
  description,
  children,
  confirmLabel,
  onConfirm,
}: AlertDialogProps) {
  const cancel = useRef<HTMLButtonElement>(null);

  return (
    <Base.Root
      defaultOpen={!trigger}
      onOpenChange={(open) => {
        if (!open) onDismiss?.();
      }}
    >
      {trigger && <Base.Trigger render={trigger} />}
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup className={styles.dialog} initialFocus={cancel}>
          <Base.Title className={styles.title}>{title}</Base.Title>
          <Base.Description className={styles.description}>{description}</Base.Description>
          <div className={styles.body}>{children}</div>
          <div className={styles.actions}>
            <Base.Close ref={cancel} render={<Button variant="ghost">Cancel</Button>} />
            <Base.Close
              disabled={confirmDisabled}
              onClick={onConfirm}
              render={<Button variant="danger">{confirmLabel}</Button>}
            />
          </div>
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}
