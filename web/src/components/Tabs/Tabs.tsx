import { Tabs as Base } from "@base-ui/react/tabs";
import type { ReactNode } from "react";
import styles from "./Tabs.module.css";

type TabsProps = {
  label: string;
  defaultValue?: string;
  items: readonly { value: string; label: string; content: ReactNode; keepMounted?: boolean }[];
};

export function Tabs({ label, items, defaultValue }: TabsProps) {
  return (
    <Base.Root defaultValue={defaultValue ?? items[0]?.value} className={styles.root}>
      <Base.List aria-label={label} activateOnFocus className={styles.list}>
        {items.map((item) => (
          <Base.Tab key={item.value} value={item.value} className={styles.tab}>
            {item.label}
          </Base.Tab>
        ))}
        <Base.Indicator className={styles.indicator} />
      </Base.List>
      {items.map((item) => (
        <Base.Panel
          keepMounted={item.keepMounted}
          key={item.value}
          value={item.value}
          className={styles.panel}
        >
          {item.content}
        </Base.Panel>
      ))}
    </Base.Root>
  );
}
