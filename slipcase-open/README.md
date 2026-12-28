# slipcase-open

The part of [Slipcase](../README.md) that opens a container's document in
whatever application normally handles it and writes edits back into the
container. A double-click starts it. It is also a command line.

## What it does

Opening a container starts a **session**. The content file is extracted into the
user's own state directory, the platform's trust-zone mark is carried onto the
copy, the directory is watched, and the document is handed to the desktop. Every
save that reaches that directory is repacked into the container atomically.

A session lasts as long as the tool is running, because detecting that an
application has finished with a file is not reliable on any of the three
platforms — roughly half of applications hand the file to an instance that is
already running, so there is no process exit to watch, and an editor frequently
does not hold the file open at all. Quitting ends every session, writing back
anything outstanding.

A session that survives a crash is put back where its container has not moved,
on the next launch, and nobody is asked about it. Only a genuine conflict (both
the content file and the container changed since they last agreed) is a question,
because that is the one case the tool cannot settle without knowing which side
somebody meant to keep.

## Using it

    slipcase-open report.slpc           # what a double-click does
    slipcase-open open report.slpc      # open the document, whatever the setting
    slipcase-open view report.slpc      # show the flyleaf in the window
    slipcase-open sessions              # what is open, and what was left behind
    slipcase-open close 6a94-0          # final repack, then clean up
    slipcase-open recover 6a94-0 --write-back
    slipcase-open recover 6a94-0 --discard
    slipcase-open policy                # which files settings come from here

The first `open` becomes the resident instance; every later invocation hands its
container to that one and exits. On a desktop with a notification service, the
instance reports and asks through notifications carrying buttons. The command
line above is always there underneath, and on macOS it is the only
interface: a save writes back silently, and `sessions` and `recover`
are how to see what is open and what was left behind.

## Policy

The set of content file extensions that may be opened is configurable by the user and
lockable by an administrator, in this order: machine policy, then user policy,
then user configuration, then the built-in default.

On **Linux** that is a root-owned `/etc/slipcase/open.toml` taking precedence
over `$XDG_CONFIG_HOME/slipcase-open/policy.toml`. The shipped policy file
documents every key and sets none of them.

On **macOS** it is the same two files. Nothing installs either: an
administrator writes `/etc/slipcase/open.toml` by hand or through whatever
their management tool uses to place a file, starting from the shipped one.
The configuration profile the design names for this platform is not built.

On **Windows** it is the registry: `SOFTWARE\Policies\Excelano\Slipcase\Open`
under `HKLM` and then `HKCU`, over the user's own
`HKCU\SOFTWARE\Excelano\Slipcase\Open`. The `Policies` subtree is the one
Windows keeps standard users out of and Group Policy clears when a policy is
withdrawn, which is what makes it the administrator's rather than anybody's.
`../packaging/windows/policy/` has an ADMX and ADML pair that puts every setting in
the Group Policy editor by name; it is a separate administrator download,
because a package runs no code at install and so cannot place files in
`PolicyDefinitions`.

The setting names and their spellings are the same on all three platforms.

`slipcase-open policy` prints both paths as this machine resolves them, what
they add up to, and where the sessions are kept. Every one of those paths comes
out of the environment, so where a file lives and where it lives by default are
two questions and only the running program answers the first.

**What a double-click opens** is `double_click`: `"content"`, the default, or
`"flyleaf"`. The window has it as a checkbox, which writes the user's own file
or key. Where a policy sets it, or where users may not extend the settings, the
checkbox is locked.

The same file sets how much the tool says. `notify = "important"` is the
default and keeps warnings, failures, questions, and the answer to anything you
did, while dropping what happens on its own: the first write-back of a session
is announced and the rest are quiet. `notify = "everything"` restores the
per-save notification. Nothing there can silence a question, and your desktop's
own per-application notification settings remain the way to switch the tool off
outright.

The allowlist is a guardrail against user error and social engineering in the
convenient path, and not a security boundary. A container is a plain ZIP and any
user can extract the content file with standard tools. The boundary is application
control: AppLocker, WDAC, and their equivalents.

## Installing and building

With the window, from the repository root: see [the README there](../README.md).

## License

MIT. See [LICENSE](../LICENSE).
