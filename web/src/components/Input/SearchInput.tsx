import { Button } from "@base-ui/react/button";
import { Input } from "@base-ui/react/input";
import { Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import styles from "./Input.module.css";

type SearchInputProps = {
  label: string;
  placeholder: string;
  onSearch: (query: string) => void;
  shortcut?: boolean;
  initialQuery?: string;
  scope?: string;
};

export function SearchInput({
  label,
  placeholder,
  onSearch,
  shortcut = false,
  initialQuery = "",
  scope,
}: SearchInputProps) {
  const [draft, setDraft] = useState({ scope, value: initialQuery });
  const query = draft.scope === scope ? draft.value : initialQuery;
  const input = useRef<HTMLInputElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const composing = useRef(false);

  useEffect(() => {
    // The URL contains a trimmed term. Preserve spaces while typing the next word.
    setDraft((current) => ({
      scope,
      value: initialQuery && current.value.trim() === initialQuery ? current.value : initialQuery,
    }));
    return () => clearTimeout(timer.current);
  }, [initialQuery, scope]);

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
    setDraft({ scope, value });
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
        <Button
          className={styles.clear}
          type="button"
          aria-label="Clear search"
          onMouseDown={(event) => event.preventDefault()}
          onClick={clear}
        >
          <X size={17} aria-hidden />
        </Button>
      ) : (
        shortcut && <kbd aria-hidden>/</kbd>
      )}
    </div>
  );
}
