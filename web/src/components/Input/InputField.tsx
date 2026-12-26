import { Field } from "@base-ui/react/field";
import { CircleAlert } from "lucide-react";
import type { ReactNode } from "react";
import styles from "./Input.module.css";

export type FieldFeedback = { disabled?: boolean; hint?: string; error?: string };

export function InputField({
  children,
  disabled,
  hint,
  error,
}: FieldFeedback & { children: ReactNode }) {
  return (
    <Field.Root className={styles.field} disabled={disabled} invalid={Boolean(error)}>
      {children}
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
