import { Menu } from "@base-ui/react/menu";
import { Ellipsis, type LucideIcon } from "lucide-react";
import type { ReactElement } from "react";
import { IconButton } from "../IconButton/IconButton";
import popup from "../Popup.module.css";
import styles from "./DropdownMenu.module.css";

type Action = {
  label: string;
  icon: LucideIcon;
  onSelect: () => void;
  disabled?: boolean;
  tone?: "danger";
};

type DropdownMenuProps = { label: string; trigger?: ReactElement; actions: readonly Action[] };

export function DropdownMenu({ label, actions, trigger }: DropdownMenuProps) {
  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label={label}
        render={trigger ?? <IconButton label={label} icon={Ellipsis} />}
      />
      <Menu.Portal>
        <Menu.Positioner className={popup.positioner} align="end" sideOffset={7}>
          <Menu.Popup className={`${popup.panel} ${styles.menu}`}>
            {actions.map(({ label, icon: Icon, onSelect, disabled, tone }) => (
              <Menu.Item
                key={label}
                className={popup.item}
                disabled={disabled}
                data-tone={tone}
                onClick={onSelect}
              >
                <Icon size={18} strokeWidth={1.8} aria-hidden />
                {label}
              </Menu.Item>
            ))}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
