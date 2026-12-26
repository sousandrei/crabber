import { Drawer } from "@base-ui/react/drawer";
import { X } from "lucide-react";
import { IconButton } from "../IconButton/IconButton";
import type { DialogProps } from "./Dialog";
import styles from "./Overlay.module.css";

export function Sheet({ trigger, title, description, children, actions }: DialogProps) {
  return (
    <Drawer.Root swipeDirection="down">
      <Drawer.Trigger render={trigger} />
      <Drawer.Portal>
        <Drawer.Backdrop className={styles.backdrop} />
        <Drawer.Viewport className={styles.viewport}>
          <Drawer.Popup className={styles.sheet}>
            <div className={styles.handle} aria-hidden />
            <div className={styles.header}>
              <Drawer.Title className={styles.title}>{title}</Drawer.Title>
              <Drawer.Close render={<IconButton label="Close" icon={X} />} />
            </div>
            {description && (
              <Drawer.Description className={styles.description}>{description}</Drawer.Description>
            )}
            <Drawer.Content className={styles.body}>{children}</Drawer.Content>
            {actions && <div className={styles.actions}>{actions}</div>}
          </Drawer.Popup>
        </Drawer.Viewport>
      </Drawer.Portal>
    </Drawer.Root>
  );
}
export const SheetClose = Drawer.Close;
