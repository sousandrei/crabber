import { Field } from "@base-ui/react/field";
import { Input } from "@base-ui/react/input";
import type { LucideIcon } from "lucide-react";
import styles from "./Input.module.css";

import { type FieldFeedback, InputField } from "./InputField";

type TextInputProps = FieldFeedback &
  Omit<Input.Props, "render" | "className" | "children" | "placeholder"> & {
    label: string;
    icon?: LucideIcon;
  };

export function TextInput({ label, icon: Icon, hint, error, disabled, ...props }: TextInputProps) {
  return (
    <InputField disabled={disabled} hint={hint} error={error}>
      <div className={styles.frame}>
        {Icon && <Icon aria-hidden size={19} />}
        <Input {...props} placeholder=" " className={styles.input} />
        <Field.Label className={styles.label}>{label}</Field.Label>
      </div>
    </InputField>
  );
}
