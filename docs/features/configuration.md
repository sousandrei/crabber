# Configuration

Use config-rs to load settings from environment variables and a YAML file whose path the user supplies to the service.

Use Serde to deserialize the settings into one application-wide Rust configuration struct. Each module owns a nested configuration struct. Logging has its own section.

## HTTP server defaults

Native and Docker installations use the same defaults.

```yaml
server:
  host: "0.0.0.0"
  port: 2722
```

## Loading and precedence

Resolve shared settings per field, in order of increasing priority.

1. Built-in defaults
2. UI settings saved in SQLite
3. YAML supplied through an explicit file path
4. Environment variables

Resolve bootstrap values such as the database location before opening SQLite. Do not search for configuration files. Leave deployment overrides in their original source. Show overridden fields as read-only in the UI and identify the source. Removing an override reveals the next applicable value.

Store UI-only settings in SQLite. User-specific preferences always belong to the user in SQLite and cannot be supplied through YAML or environment variables. A deployment can preconfigure shared settings and integration credentials for [first-run setup](setup.md).

Use the `CRABBER_` prefix and single underscores. For example, `CRABBER_SERVER_PORT=8080` overrides `server.port` while preserving the configured `server.host`. The corresponding host variable is `CRABBER_SERVER_HOST`.

## Credentials

Encrypt credentials saved through the UI in SQLite. Generate an encryption key automatically and store it separately from the database in a restricted file in the application data directory. Administrators can supply a deployment key instead. Keep the matching keys available for database restores.

Never persist a human user's Jellyfin password. Store the generated [Jellyfin service account](jellyfin.md#connection-and-sign-in) credentials encrypted. By default, `jellyfin.key` and `indexers.key` sit beside the database. The `jellyfin.keyfile` and `indexers.keyfile` settings override these encryption file paths.

Mask saved credentials in settings, allow replacement without revealing the previous value and redact secrets from logs. Never return stored credentials to the browser.

## Invalid configuration

Stop startup and report the problem if an explicitly supplied file is missing or unreadable, YAML is malformed, a configuration key is unknown or a value is invalid. Never silently substitute defaults for invalid configuration.

Missing first-run integration details lead to [setup](setup.md). A temporary network outage is an operational failure. Validate proposed UI changes [before saving](setup.md#validate-before-saving).
