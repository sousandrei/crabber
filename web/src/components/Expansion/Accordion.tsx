import { Accordion as Base } from "@base-ui/react/accordion";
import { ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import styles from "./Expansion.module.css";

type AccordionProps = {
  items: readonly { value: string; before?: ReactNode; label: ReactNode; content: ReactNode }[];
  defaultValue?: string[];
};

export function Accordion({ items, defaultValue }: AccordionProps) {
  return (
    <Base.Root multiple defaultValue={defaultValue} className={styles.group}>
      {items.map((item) => (
        <Base.Item className={styles.item} key={item.value} value={item.value}>
          <div className={styles.headingRow}>
            {item.before}
            <Base.Header className={styles.header}>
              <Base.Trigger className={styles.trigger}>
                {item.label}
                <ChevronDown size={18} aria-hidden />
              </Base.Trigger>
            </Base.Header>
          </div>
          <Base.Panel className={styles.panel}>
            <div className={styles.content}>{item.content}</div>
          </Base.Panel>
        </Base.Item>
      ))}
    </Base.Root>
  );
}
