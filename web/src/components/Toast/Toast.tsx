import { Toast as Base } from "@base-ui/react/toast";
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "../Button/Button";
import { IconButton } from "../IconButton/IconButton";
import styles from "./Toast.module.css";

const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, error: CircleAlert };
type Notice = {
  id?: string;
  tone: keyof typeof icons;
  title: string;
  description?: string;
  action?: { label: string; onClick: () => void };
};

export function useToast() {
  const { add } = Base.useToastManager<Notice>();
  return (notice: Notice) =>
    add({
      id: notice.id,
      title: notice.title,
      description: notice.description,
      type: notice.tone,
      data: notice,
      timeout: notice.action ? 0 : undefined,
    });
}

function Notifications() {
  const { toasts, close } = Base.useToastManager<Notice>();
  return (
    <Base.Portal>
      <Base.Viewport className={styles.viewport}>
        {toasts.map((toast) => {
          const Icon = icons[toast.data?.tone ?? "info"];
          const action = toast.data?.action;
          return (
            <Base.Root
              className={styles.toast}
              key={toast.id}
              toast={toast}
              swipeDirection={["left", "right"]}
            >
              <Base.Content className={styles.content}>
                <Icon className={styles.icon} size={21} aria-hidden />
                <div className={styles.message}>
                  <Base.Title className={styles.title} />
                  <Base.Description className={styles.description} />
                  {action && (
                    <Base.Action
                      onClick={() => {
                        close(toast.id);
                        action.onClick();
                      }}
                      render={<Button variant="ghost" />}
                    >
                      {action.label}
                    </Base.Action>
                  )}
                </div>
                <Base.Close
                  aria-hidden={false}
                  render={<IconButton label="Dismiss notification" icon={X} />}
                />
              </Base.Content>
            </Base.Root>
          );
        })}
      </Base.Viewport>
    </Base.Portal>
  );
}

export function ToastProvider({ children }: { children: ReactNode }) {
  return (
    <Base.Provider limit={3} timeout={5000}>
      {children}
      <Notifications />
    </Base.Provider>
  );
}
