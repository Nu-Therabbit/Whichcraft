# Git and SSH configuration

Open **Git & SSH** in the sidebar and choose **Git config** or **SSH**. Both tabs share the repository choice. Each tab keeps its own executable choice. The page manages configuration files independently of Tool Installation Selections and Tool Profiles. Configuration details use English fallback in other interface languages.

## Inspect a repository

Choose a repository to see the commit name and email supplied by native Git, each field's source, and the ordered configuration sources. With Global configuration selected, inspect system/global configuration without choosing a repository. The executable picker uses Git installations Whichcraft has already found; it does not change the selected Tool Installation.

Identity shows commit identity and authentication-related references. includeIf lists conditional rules; Behavior and All configuration expose other settings. Commit identity does not establish a hosting-service login. If Git refuses a repository because of ownership, the app explains the refusal and supplies a safe.directory command for you to review and run yourself; it does not change trust settings.

## Supported changes

| Workspace | Editable through forms |
| --- | --- |
| Git config | Existing user.name, user.email, and core.sshCommand occurrences in supported writable sources |
| includeIf | Add or edit global gitdir, gitdir/i, and hasconfig:remote.*.url rules pointing to existing files |
| SSH | One existing IdentityFile occurrence in its declaring writable source, or a new Host block in the selected client's user configuration |

Click Edit, change the form, and select Preview to review the exact target and diff. Conditional-rule impact compares the selected and remembered repositories; it does not scan every repository on the machine. A matched rule may leave the effective email unchanged because a local value overrides it. A result marked unresolved is not a verified prediction.

Preview and Cancel do not write configuration. Apply validates the plan again, publishes the file change, then reads it back. Refresh and preview again if the context or a dependency changed. Switching between Git config and SSH shows an editor only in the workspace that owns its draft.

## SSH evidence

SSH shows hosts, configuration sources, ordered identity references, and public-key metadata. It starts from the client Git would use and lets you choose another detected client. Windows OpenSSH and Git's bundled SSH can read different files. Relative Include paths use the client's configuration context; relative IdentityFile paths use Git's working directory.

Inspection does not connect to a server, execute configured commands, alter known_hosts, or manage agent identities. It does not show private-key contents. Dynamic Match conditions remain unresolved, and key references do not prove authentication success.

## Add a host

Under **Hosts**, **Add host** opens one form for `Host`, `HostName`, `User`, `Port`, `IdentityFile` and `IdentitiesOnly`. Several names in `Host` are separated by spaces; wildcards are not accepted. `IdentityFile` is an existing key file, written as a full path or one starting with `~/`; its contents are never read. The button is off, with the reason shown, when the selected client's user configuration does not exist, is read-only or cannot be parsed. Whichcraft does not create that file.

Buttons above the fields fill `Host`, `HostName`, `User` and `Port` from the SSH URLs of your Git remotes, or from GitHub, GitLab and Bitbucket. A remote is offered only for `ssh://`, `git+ssh://`, `ssh+git://` and `[user@]host:path` URLs that no `insteadOf` rewrites. Host names keep the remote's spelling, because OpenSSH matches `Host` lines case-sensitively. A name some `Host` line already declares is not offered again. Nothing contacts a server or reads `known_hosts`.

OpenSSH keeps the first value it finds, so the block goes before the first `Match` or wildcard `Host` block, above the comments attached to it, and otherwise at the end of the file. **Preview** shows the path, the added lines, and warnings where an earlier line already sets a value for the name, another `IdentityFile` is tried first, a `Match` condition cannot be evaluated, or Git's SSH command sets `-i` or `-F`. Neither Preview nor Apply runs `ssh`, and a written block does not prove that authentication succeeds.

**Undo** removes only the added block. It stops without writing if the block was changed, appears twice, or has gained lines underneath that would move into the block above.

## Open in editor

Each file under **Config files**, and each file a selected host is declared in, has an **Open in editor** button. It starts Notepad from the Windows system folder with that one file. Whichcraft does not read an editor setting from Git or the environment. Edits made in Notepad have no Whichcraft Preview or Undo; save, then select **Refresh**. A plan reviewed before the edit is refused. The button is off while Whichcraft runs as administrator, so the editor does not get administrator rights. Read-only files open too, and Windows decides whether a save is allowed.

## Undo and limits

Undo reverses the latest successful configuration operation across Git and SSH, including after restart. It preserves unrelated later edits and refuses a conflicting or ambiguous target. Interrupted or unverified operations appear in the recovery banner. There is one configuration Undo level, separate from Environment and Tools.

System and worktree-specific sources are inspection-only. Unsupported syntax, encodings, protected/redirected sources, and secret-bearing entries can also be read-only. The forms do not create configuration or identity files, generate keys, change or delete existing Host blocks, delete/reorder rules, or edit arbitrary text; use **Open in editor** for that. Writes require a filesystem that supports the Windows transactional publication guard.

Remote-URL rules require Git 2.36 or newer. Impact preview requires Git 2.32 or newer; local-source edits and shared global/local include chains can be unresolved. Repository trust failures are not bypassed. Configuration changes do not switch tool versions or create per-project Tool Profiles.

The [feature spec](../.scratch/git-ssh-config/spec.md), [implementation evidence](../.scratch/git-ssh-config/implementation.md), and [ADR-0007](adr/0007-native-git-authority-and-separate-config-journal.md) record the full acceptance contract and capability limits.
