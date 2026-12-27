import { Avatar } from "@base-ui/react/avatar";
import { Button } from "@base-ui/react/button";
import { Menu } from "@base-ui/react/menu";
import { Check, LogOut, Monitor, Moon, Settings, Sun } from "lucide-react";
import { useState } from "react";
import popup from "../../components/Popup.module.css";
import styles from "./AccountMenu.module.css";
import nav from "./NavigationBar.module.css";
import { applyTheme, preferredTheme } from "./theme";

const choices = [
  { value: "system", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

export function AccountMenu({
  username,
  onSettings,
  onSignOut,
}: {
  username: string;
  onSettings?: () => void;
  onSignOut: () => void;
}) {
  const [theme, setTheme] = useState(preferredTheme);

  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label={`Profile for ${username}`}
        render={<Button className={nav.avatar} />}
      >
        <Avatar.Root aria-hidden>
          <Avatar.Fallback>{Array.from(username)[0]?.toUpperCase()}</Avatar.Fallback>
        </Avatar.Root>
      </Menu.Trigger>
      <Menu.Portal role="region" aria-label="Account options">
        <Menu.Positioner className={popup.positioner} align="end" sideOffset={10}>
          <Menu.Popup
            aria-label={`Account for ${username}`}
            className={`${popup.panel} ${styles.menu}`}
          >
            <div className={styles.profile}>
              <strong>{username}</strong>
              <span>{onSettings ? "Administrator" : "Viewer"}</span>
            </div>
            <Menu.Separator className={styles.line} />
            <Menu.Group>
              <Menu.GroupLabel className={styles.heading}>Appearance</Menu.GroupLabel>
              <Menu.RadioGroup
                value={theme}
                onValueChange={(value: string) => {
                  applyTheme(value);
                  setTheme(value);
                }}
              >
                {choices.map(({ value, label, icon: Icon }) => (
                  <Menu.RadioItem
                    key={value}
                    value={value}
                    className={popup.item}
                    closeOnClick={false}
                  >
                    <Icon size={18} aria-hidden />
                    {label}
                    <Menu.RadioItemIndicator className={styles.check}>
                      <Check size={17} aria-hidden />
                    </Menu.RadioItemIndicator>
                  </Menu.RadioItem>
                ))}
              </Menu.RadioGroup>
            </Menu.Group>
            <Menu.Separator className={styles.line} />
            {onSettings && (
              <Menu.Item className={popup.item} onClick={onSettings}>
                <Settings size={18} aria-hidden />
                Administration
              </Menu.Item>
            )}
            <Menu.Item className={popup.item} onClick={onSignOut}>
              <LogOut size={18} aria-hidden />
              Sign out
            </Menu.Item>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
