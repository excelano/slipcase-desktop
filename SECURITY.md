# Security Policy

## Reporting a vulnerability

Please report suspected vulnerabilities privately, using the **Report a vulnerability** button on the Security tab of this repository. If that button is not there, or you would rather not go through GitHub, email david.anderson@excelano.com instead. I aim to respond within seven days.

Please do not open public issues for security problems.

## Supported versions

The latest release receives security fixes. Older versions are not supported.
A fix ships in a new release; update the way you installed.

## What Slipcase can access

Slipcase is two programs: `slipcase-open`, which a double-click starts, and
`slipcase-desktop`, the window. Both run locally, make no network connection of
any kind, have no account and no telemetry, and can read and write only what
your operating-system user already can.

Containers are read and written entirely through `slpc`, the library in
`excelano/slpc-rust`, which has a security policy of its own covering the format
and the command-line tool.

### Opening a document

`slipcase-open` reads the container it is asked to open, validates it through the `slpc` library, and extracts the content file. Before anything is extracted it checks the content file's extension against policy, and refuses a content file whose bytes are an executable image or a shebang script under a name claiming otherwise. It then asks the platform to open the extracted copy with whatever application is registered for that extension: `xdg-open` on Linux, `open` on macOS, and `ShellExecuteEx` on Windows with its zone check left on. It runs no program of its own choosing and carries no table of file types.

**It writes the container back.** While a session is open, every save of the content file is repacked into a temporary container beside the original, validated, and renamed over it. The flyleaf member and any members the tool does not recognize are preserved byte for byte. On Windows and macOS the container's trust-zone mark (Mark of the Web, `com.apple.quarantine`) is copied onto the extracted content file and carried onto each replacement, and a write-back that cannot carry it fails rather than replacing a marked container with an unmarked one. On Linux the mark is the `user.xdg.origin.url` attribute, which the desktop treats as a note rather than a gate: it is carried where it can be, and a failure to carry it stops nothing.

It reads its settings from `/etc/slipcase/open.toml` and `$XDG_CONFIG_HOME/slipcase-open/policy.toml` on Linux and macOS, and from `SOFTWARE\Policies\Excelano\Slipcase\Open` under `HKLM` and `HKCU` and the user's own `HKCU\SOFTWARE\Excelano\Slipcase\Open` on Windows. It reports and asks through the desktop's notification service (D-Bus `org.freedesktop.Notifications` on Linux, toasts and a tray icon on Windows) or, where there is none, on the terminal.

A second invocation hands its container to the running instance through a local endpoint restricted to your user: a Unix socket in a directory only you can enter, under `$XDG_RUNTIME_DIR` where the platform sets it, or a named pipe whose ACL names your account on Windows.

**The extension allowlist is not a security boundary.** A container is a plain ZIP and anyone can extract its content file with standard tools. The allowlist guards the convenient path against mistakes and social engineering; the boundary is application control such as AppLocker or WDAC.

### The window

The window writes where you point it: a container you save or make, and a content
file you extract. Its Open button starts `slipcase-open`, so the same policy
decides. Extract writes the content file whatever the policy says, because it
launches nothing. The card says where the container came from and what the
platform says would open the content file. The window ships no table mapping
filenames to types.

**It carries provenance rather than stripping it.** A container marked by the
platform as having arrived from elsewhere (`com.apple.quarantine`, a
`Zone.Identifier` stream, `user.xdg.origin.url`) passes that mark to the content
file extracted from it and keeps it on the container when you edit and save, in either program.
Without that, an application like this one is a tool for laundering the mark,
which is the property that made container attachments a favored delivery
mechanism.

## What Slipcase stores

Each open session is a directory of its own, mode 0700, holding a small TOML record (the container's path, the content file's name, the session start, the write-back count, and the container's CRC at the last moment the two agreed) and a `content/` directory holding the extracted content file. The directories live under `$XDG_STATE_HOME/slipcase-open/sessions` on Linux, `~/Library/Application Support/slipcase-open/sessions` on macOS, and `%LOCALAPPDATA%\slipcase-open\sessions` on Windows, or the package's `LocalCache` when installed as an MSIX. `slipcase-open policy` prints the path this machine resolves.

A session directory is removed when its session closes cleanly. One left by a crash, or by an application still working in it at close, stays until the next launch puts the edit back or asks about it. Until then a copy of the content file sits in your state directory, which backup and sync software may capture; the packaged Windows location is excluded from roaming and device backup.

The front-door socket is runtime state and goes with the instance or at logout.

A lock file for each container that has been written, empty and named for a hash
of the container's path, is in a `locks` directory beside the sessions, and stays.

The window remembers the directory of the last container you opened, in
`$XDG_STATE_HOME/slipcase-desktop/last-folder`, or
`~/.local/state/slipcase-desktop/last-folder` where that variable is unset, so
the file dialog opens somewhere useful. On Windows it is written only where
`HOME` is set. Its checkbox for what a double-click opens writes one key in your
own settings, in the file or registry key named above. On Linux, asking what
would open a content file writes an empty file with its name into a private
temporary directory, removed as soon as the answer is in.

## What a conformance verdict does not mean

Slipcase reports whether a container conforms to the format specification. That
is a statement about the file's structure and says nothing about whether its
content file is safe, whether the container is what it claims to be, or who
produced it. The format defines no signature, no checksum, and no encryption of
its own.

## Verifying releases

Every GitHub release has the `.deb` packages and the MSIX,
built by `build-release`, the release program in excelano/shipping, from the
tagged commit using the packaging under `packaging/` in this repository, which
is public and auditable. The release attaches no checksum file, so a download
from it is vouched for only by where it came from. Packages served from the
Excelano apt repository are signed; https://excelano.com/apt/ has the key and
the one-line setup.
