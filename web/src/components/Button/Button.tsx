import { Button as BaseButton } from "@base-ui/react/button";
import { LoaderCircle } from "lucide-react";
import styles from "./Button.module.css";

type ButtonProps = Omit<BaseButton.Props, "className" | "render" | "nativeButton"> & {
  variant?: "primary" | "secondary" | "ghost" | "success" | "danger";
  pending?: boolean;
};

export function Button({
  variant = "primary",
  pending = false,
  disabled,
  children,
  ...props
}: ButtonProps) {
  return (
    <BaseButton
      {...props}
      className={styles.button}
      data-variant={variant}
      disabled={disabled || pending}
      focusableWhenDisabled={pending && !disabled}
      aria-busy={pending}
    >
      {pending && <LoaderCircle aria-hidden className={styles.spinner} />}
      <span className={styles.label}>{children}</span>
    </BaseButton>
  );
}
