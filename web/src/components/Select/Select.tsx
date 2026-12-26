import { Select as Base } from "@base-ui/react/select";
import { Check, ChevronDown } from "lucide-react";
import popup from "../Popup.module.css";
import styles from "./Select.module.css";

type SelectProps<Value extends string> = {
  label: string;
  options: readonly { value: Value; label: string; disabled?: boolean }[];
  value: NoInfer<Value>;
  onValueChange: (value: Value) => void;
  disabled?: boolean;
  name?: string;
};

export function Select<Value extends string>({
  label,
  options,
  value,
  onValueChange,
  disabled,
  name,
}: SelectProps<Value>) {
  return (
    <Base.Root<Value>
      name={name}
      disabled={disabled}
      items={options}
      value={value}
      onValueChange={(next) => {
        if (next !== null) onValueChange(next);
      }}
    >
      <Base.Trigger className={styles.trigger} aria-label={label}>
        <span className={styles.label} aria-hidden>
          {label}
        </span>
        <Base.Value className={styles.value} />
        <Base.Icon className={styles.icon}>
          <ChevronDown size={18} aria-hidden />
        </Base.Icon>
      </Base.Trigger>
      <Base.Portal>
        <Base.Positioner
          className={popup.positioner}
          align="start"
          sideOffset={7}
          alignItemWithTrigger={false}
        >
          <Base.Popup className={popup.panel}>
            <Base.List className={styles.list}>
              {options.map((option) => (
                <Base.Item
                  className={popup.item}
                  key={option.value}
                  value={option.value}
                  disabled={option.disabled}
                >
                  <Base.ItemText>{option.label}</Base.ItemText>
                  <Base.ItemIndicator className={styles.check}>
                    <Check aria-hidden size={17} />
                  </Base.ItemIndicator>
                </Base.Item>
              ))}
            </Base.List>
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
