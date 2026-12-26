import { Radio } from "@base-ui/react/radio";
import { RadioGroup as Base } from "@base-ui/react/radio-group";
import styles from "./Choice.module.css";

type RadioGroupProps<Value extends string> = {
  label: string;
  name?: string;
  options: readonly { label: string; value: Value; description?: string; disabled?: boolean }[];
  value: NoInfer<Value>;
  onValueChange: (value: Value) => void;
};

export function RadioGroup<Value extends string>({
  label,
  name,
  options,
  value,
  onValueChange,
}: RadioGroupProps<Value>) {
  return (
    <Base<Value> aria-label={label} name={name} value={value} onValueChange={onValueChange}>
      {options.map((option) => (
        <Radio.Root
          key={option.value}
          className={styles.row}
          value={option.value}
          disabled={option.disabled}
        >
          <span className={styles.control}>
            <Radio.Indicator className={styles.dot} />
          </span>
          <span>
            {option.label}
            {option.description && <span className={styles.detail}>{option.description}</span>}
          </span>
        </Radio.Root>
      ))}
    </Base>
  );
}
