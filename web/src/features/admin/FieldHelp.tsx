import { Button } from "@base-ui/react/button";
import { Info, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Popover } from "../../components/Popover/Popover";
import styles from "./Connections.module.css";

type Help = { title: string; text: string };

function HelpButton({ title, text }: Help) {
  return (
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
  );
}

export function FieldHelp({ title, text, children }: Help & { children: ReactNode }) {
  return (
    <div className={styles.helpField}>
      {children}
      <HelpButton title={title} text={text} />
    </div>
  );
}

export function SectionHeading({ title, text, icon: Icon }: Help & { icon: LucideIcon }) {
  return (
    <div className={styles.heading}>
      <h2>
        <Icon aria-hidden />
        {title}
      </h2>
      <HelpButton title={title} text={text} />
    </div>
  );
}
