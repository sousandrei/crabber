import { Button } from "@base-ui/react/button";
import { Info } from "lucide-react";
import type { ReactNode } from "react";
import { Popover } from "../../components/Popover/Popover";
import styles from "./Connections.module.css";

export function FieldHelp({
  title,
  text,
  children,
}: {
  title: string;
  text: string;
  children: ReactNode;
}) {
  return (
    <div className={styles.helpField}>
      {children}
      <Popover
        title={title}
        trigger={
          <Button type="button" className={styles.info} aria-label={`About ${title}`}>
            <Info size={18} aria-hidden />
          </Button>
        }
      >
        {text}
      </Popover>
    </div>
  );
}
