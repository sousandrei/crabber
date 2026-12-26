import { Field } from "@base-ui/react/field";
import { PasswordFieldPreview as Password } from "@base-ui/react/password-field";
import { Eye, EyeOff, LockKeyhole } from "lucide-react";
import styles from "./Input.module.css";
import { type FieldFeedback, InputField } from "./InputField";

type PasswordInputProps = Omit<
  Password.Input.Props,
  "render" | "className" | "children" | "placeholder"
> &
  FieldFeedback & { label: string };

export function PasswordInput({ label, disabled, hint, error, ...props }: PasswordInputProps) {
  return (
    <InputField disabled={disabled} hint={hint} error={error}>
      <Password.Root>
        <Password.Group className={styles.frame}>
          <LockKeyhole aria-hidden size={19} />
          <Password.Input
            autoComplete="current-password"
            {...props}
            placeholder=" "
            className={styles.input}
          />
          <Field.Label className={styles.label}>{label}</Field.Label>
          <Password.Toggle
            aria-label="Show password"
            className={styles.reveal}
            render={(button, { revealed }) => {
              const Icon = revealed ? EyeOff : Eye;
              return (
                <button {...button} type="button">
                  <Icon size={20} aria-hidden />
                </button>
              );
            }}
          />
        </Password.Group>
      </Password.Root>
    </InputField>
  );
}
