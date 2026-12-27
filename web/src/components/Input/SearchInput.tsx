import { Input } from "@base-ui/react/input";
import { Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { IconButton } from "../IconButton/IconButton";
import styles from "./Input.module.css";

type SearchInputProps = {
  label: string;
  placeholder: string;
  onSearch: (query: string) => void;
  shortcut?: boolean;
  initialQuery?: string;
};

export function SearchInput({
  label,
  placeholder,
  onSearch,
  shortcut = false,
  initialQuery = "",
}: SearchInputProps) {
  const [query, setQuery] = useState(initialQuery);
  const input = useRef<HTMLInputElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    setQuery(initialQuery);
    clearTimeout(timer.current);
  }, [initialQuery]);
  const composing = useRef(false);

  useEffect(() => () => clearTimeout(timer.current), []);

  useEffect(() => {
    if (!shortcut) return;
    function focusSearch(event: KeyboardEvent) {
      if (
        event.key !== "/" ||
        event.defaultPrevented ||
        event.isComposing ||
        event.altKey ||
        event.metaKey ||
        event.ctrlKey
      )
        return;
      const target = event.target;
      if (
        target instanceof HTMLElement &&
        (target.isContentEditable || target.closest("input,textarea,select,[role=textbox]"))
      )
        return;
      event.preventDefault();
      input.current?.focus();
    }
    document.addEventListener("keydown", focusSearch);
    return () => document.removeEventListener("keydown", focusSearch);
  }, [shortcut]);

  function update(value: string) {
    setQuery(value);
    clearTimeout(timer.current);
    if (composing.current) return;
    const term = value.trim();
    if (!term) {
      onSearch("");
      return;
    }
    timer.current = setTimeout(() => onSearch(term), 300);
  }

  function clear() {
    update("");
    input.current?.focus();
  }

  return (
    <div className={`${styles.frame} ${styles.search}`}>
      <Search aria-hidden size={20} />
      <Input
        ref={input}
        type="search"
        aria-label={label}
        aria-keyshortcuts={shortcut ? "/" : undefined}
        className={styles.input}
        placeholder={placeholder}
        value={query}
        onValueChange={update}
        onCompositionStart={() => {
          composing.current = true;
          clearTimeout(timer.current);
        }}
        onCompositionEnd={(event) => {
          composing.current = false;
          update(event.currentTarget.value);
        }}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing || composing.current) return;
          if (event.key === "Enter") {
            event.preventDefault();
            clearTimeout(timer.current);
            onSearch(query.trim());
          } else if (event.key === "Escape" && query) {
            event.preventDefault();
            event.stopPropagation();
            clear();
          }
        }}
      />
      {query ? (
        <IconButton type="button" label="Clear search" icon={X} onClick={clear} />
      ) : (
        shortcut && <kbd aria-hidden>/</kbd>
      )}
    </div>
  );
}
