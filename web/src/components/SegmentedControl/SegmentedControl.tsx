import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import type { CSSProperties } from "react";
import styles from "./SegmentedControl.module.css";

type SegmentedControlProps<Value extends string> = {
  label: string;
  options: readonly { value: Value; label: string }[];
  value: NoInfer<Value>;
  onValueChange: (value: Value) => void;
};

export function SegmentedControl<Value extends string>({
  label,
  options,
  value,
  onValueChange,
}: SegmentedControlProps<Value>) {
  const selected = options.findIndex((option) => option.value === value);
  const indicator = {
    "--count": options.length,
    "--selected": selected,
  } as CSSProperties;

  return (
    <RadioGroup<Value>
      aria-label={label}
      aria-orientation="horizontal"
      className={styles.group}
      style={indicator}
      data-selected={selected >= 0}
      value={value}
      onValueChange={onValueChange}
    >
      {options.map((option) => (
        <Radio.Root key={option.value} value={option.value} className={styles.option}>
          {option.label}
        </Radio.Root>
      ))}
    </RadioGroup>
  );
}
