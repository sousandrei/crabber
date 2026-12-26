import { Collapsible } from "@base-ui/react/collapsible";
import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import styles from "./Expansion.module.css";

export function Disclosure({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Collapsible.Root className={styles.disclosure}>
      <Collapsible.Trigger className={styles.trigger}>
        <ChevronRight size={16} aria-hidden />
        {label}
      </Collapsible.Trigger>
      <Collapsible.Panel className={styles.panel}>
        <div className={styles.content}>{children}</div>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}
