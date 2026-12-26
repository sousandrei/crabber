import { Field } from "@base-ui/react/field";
import { Input } from "@base-ui/react/input";
import { CircleAlert, type LucideIcon } from "lucide-react";
import styles from "./Input.module.css";

type TextInputProps = Omit<Input.Props, "render" | "className" | "children"> & {
  label: string;
  icon?: LucideIcon;
  hint?: string;
  error?: string;
};

export function TextInput({ label, icon: Icon, hint, error, disabled, ...props }: TextInputProps) {
  return (
    <Field.Root className={styles.field} disabled={disabled} invalid={Boolean(error)}>
      <Field.Label className={styles.label}>{label}</Field.Label>
      <div className={styles.frame}>
        {Icon && <Icon aria-hidden size={19} />}
        <Input {...props} className={styles.input} />
      </div>
      {error ? (
        <Field.Error match={true} className={styles.error}>
          <CircleAlert size={16} aria-hidden />
          {error}
        </Field.Error>
      ) : (
        hint && <Field.Description className={styles.hint}>{hint}</Field.Description>
      )}
    </Field.Root>
  );
}
