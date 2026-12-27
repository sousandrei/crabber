import { existsSync, readFileSync, renameSync, writeFileSync } from "node:fs";

const file = "/state/accounts.json";

export function loadAccounts() {
  if (existsSync(file)) return JSON.parse(readFileSync(file, "utf8"));
}

export function saveAccounts(accounts) {
  const temporary = `${file}.tmp`;
  writeFileSync(temporary, JSON.stringify(accounts, null, 2), { mode: 0o600 });
  renameSync(temporary, file);
}
