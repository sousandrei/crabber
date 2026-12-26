import { Popover as Base } from "@base-ui/react/popover";
import { X } from "lucide-react";
import type { ReactElement, ReactNode } from "react";
import { IconButton } from "../IconButton/IconButton";
import popup from "../Popup.module.css";
import styles from "./Popover.module.css";

type PopoverProps = {
  trigger: ReactElement;
  title: string;
  children: ReactNode;
};

export function Popover({ trigger, title, children }: PopoverProps) {
  return (
    <Base.Root>
      <Base.Trigger render={trigger} />
      <Base.Portal>
        <Base.Positioner
          className={popup.positioner}
          sideOffset={10}
          align="end"
          collisionPadding={12}
        >
          <Base.Popup className={`${popup.panel} ${styles.content}`}>
            <div className={styles.header}>
              <Base.Title className={styles.title}>{title}</Base.Title>
              <Base.Close render={<IconButton label="Close" icon={X} />} />
            </div>
            {children}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
