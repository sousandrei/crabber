const key = "crabber.theme";

export function preferredTheme() {
  return localStorage.getItem(key) ?? "system";
}

export function applyTheme(theme: string) {
  document.documentElement.dataset.theme = theme;
  localStorage.setItem(key, theme);
}
