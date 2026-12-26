import { Tooltip as Base } from "@base-ui/react/tooltip";
import { type ReactElement, useId, useState } from "react";
import styles from "./Tooltip.module.css";

type TooltipProps = {
  children: ReactElement;
  text: string;
  side?: "top" | "bottom" | "left" | "right";
};

export function Tooltip({ children, text, side = "top" }: TooltipProps) {
  const id = useId();
  const [open, setOpen] = useState(false);

  return (
    <Base.Root open={open} onOpenChange={setOpen}>
      <Base.Trigger
        render={children}
        title=""
        delay={400}
        aria-describedby={open ? id : undefined}
      />
      <Base.Portal>
        <Base.Positioner side={side} sideOffset={9} className={styles.positioner}>
          <Base.Popup role="tooltip" id={id} className={styles.popup}>
            {text}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
export const TooltipGroup = Base.Provider;
