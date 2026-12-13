# Termius and other SSH clients

**English** · [Русский](ssh-clients.ru.md)

Source review dated **12 December 2026**. This translation preserves the original review date, pricing and scope.

This research for Tero compares published Termius features with 18 other clients and terminals. It covers vendor pages, documentation, pricing and developer repositories. The reviewers did not install the applications, connect to servers or measure speed and memory use. Each entry describes what its source reported.

Public information limits coverage of proprietary products. Features vary by release, store, OS, subscription and server configuration. The review covers documented workflows and omits some settings and shortcuts. An unconfirmed feature may still exist. Prices reflect the pages on the review date, without currency conversions or tax assumptions.

## Reading the tables

- **Desktop** covers Windows, macOS and Linux unless a row specifies a narrower range.
- **Mobile** covers iOS, iPadOS and Android. A feature documented for iOS may differ on Android.
- **Starter, Pro, Team, Business and Enterprise** are Termius plan names. Access to a feature and permission to sync its data are separate questions.
- **Unconfirmed** means that the public source did not establish the plan, platform or behavior.
- **T01–T96** are row IDs for discussing requirements in this study.

## Termius platforms and plans

Termius lists Windows, macOS, Linux, iOS, iPadOS and Android. Its Windows page lists Windows 10 and 11 on x64 and x86. It does not list a native Windows Arm64 build. [Platforms](https://termius.com/), [Windows](https://termius.com/free-ssh-client-for-windows).

| Plan | Listed price | Main features |
|---|---|---|
| Starter | Free, including commercial use | Local vault, SSH/SFTP, autocomplete and port forwarding |
| Pro | USD 10/month billed annually | Personal cloud vault, device sync, session logs and snippet automation |
| Team | USD 20/seat/month billed annually | One shared vault, collaboration, shared logs and consolidated billing |
| Business | USD 30/seat/month billed annually | Multiple shared vaults and access controls. SAML SSO costs extra |
| Enterprise | Custom pricing | SAML SSO, access to the SOC 2 Type II report and negotiated billing and support |

Prices come from the vendor’s plan comparison. The review excluded monthly commitments and regional store purchases. [Termius pricing](https://termius.com/pricing).

Starting with desktop 10.1.0 on September 21, 2026, proxies, agent forwarding, host chains and serial connections became free. Older comparisons that assign them to Pro predate this change. [Changelog desktop](https://docs.termius.com/changelog/desktop).

The Windows page also marked workspaces, broadcast, regular snippets with multi-execution and Multiplayer as free. Startup snippets and logs required Pro. The pricing label “Snippets automation” therefore applies to a subset of snippet operations. These labels covered Windows. Mobile plan parity was not verified. [Windows features](https://termius.com/free-ssh-client-for-windows).

## Termius feature catalog

### Connections and routing

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T01 | SSH | Save an address, port and credentials. Authenticate by password or key | [Connections](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server) |
| T02 | Multiple protocols per host | Configure SSH, SFTP, Mosh and Telnet separately in one profile | [Data model](https://docs.termius.com/getting-started/what-is-termius) |
| T03 | Quick connect | Enter `ssh user@host` in search or double-click a saved host | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T04 | Mosh | Survives network changes. Requires a configured Mosh server, version 1.3.0 or later | [Mosh](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#mosh-mobile-shell) |
| T05 | Telnet | Connect to Telnet devices | [Connections](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server) |
| T06 | Serial | Connect through a serial port. The Windows Store build has restrictions | [Serial](https://docs.termius.com/help-center/troubleshooting/serial-connections-dont-work-on-microsoft-windows-store-builds) |
| T07 | Local terminal | Open a local shell alongside remote sessions. Mac App Store and Snap builds have restrictions | [Installation](https://docs.termius.com/getting-started/download-termius) |
| T08 | Host chaining | Route through several SSH hosts. Chains can also be set on groups | [Host chains](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#connect-through-a-jump-host) |
| T09 | HTTP and SOCKS5 proxies | Specify address, port and credentials. Instructions cover desktop and mobile | [Proxies](https://docs.termius.com/organize-and-connect-to-hosts/connecting-to-a-server#connect-through-a-proxy) |
| T10 | Local forwarding | Reach a service through a local listening port | [Tunnels](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T11 | Remote forwarding | Expose a port on the remote side of the SSH connection | [Tunnels](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T12 | Dynamic forwarding | Create a dynamic SOCKS tunnel | [Tunnels](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T13 | Tunnel rules | Set up rules in a wizard, list active rules and start or stop saved ones | [Tunnel management](https://docs.termius.com/organize-and-connect-to-hosts/port-forwarding-and-tunneling) |
| T14 | Agent forwarding | Forward requests to the built-in Termius SSH agent | [Windows](https://termius.com/free-ssh-client-for-windows) |

### Managing and importing hosts

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T15 | Hosts | Store addresses, names, labels, tags, protocols and credential references | [Data model](https://docs.termius.com/getting-started/what-is-termius) |
| T16 | Nested groups | Organize environments in a tree. A group includes hosts in its subgroups | [Groups](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T17 | Inheritance | Hosts can override inherited protocols, credentials, chains, proxies, environment, theme and startup snippets | [Groups](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T18 | Tags and search | Find and classify hosts across the group tree | [Groups and tags](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T19 | Bulk moves | Move several hosts to another group, including by drag and drop on desktop | [Groups](https://docs.termius.com/organize-and-connect-to-hosts/groups-and-tags) |
| T20 | Environment variables | Send host or group values during SSH login. The server must allow them through `AcceptEnv` | [Environment variables](https://docs.termius.com/terminal/environment-variables) |
| T21 | OpenSSH import | Import settings, known hosts and keys from `~/.ssh`. Ignores `ProxyCommand`. `IdentityFile` requires the vendor download | [Import](https://docs.termius.com/getting-started/import-existing-hosts) |
| T22 | CSV import | Use a template for addresses, protocols, groups, tags and credentials | [Import](https://docs.termius.com/getting-started/import-existing-hosts) |
| T23 | PuTTY import | Import connections, tunnels and keys directly on Windows or from an exported `.reg` file elsewhere | [Import](https://docs.termius.com/getting-started/import-existing-hosts) |
| T24 | MobaXterm import | Import sessions, folders and SSH tunnels | [Import](https://docs.termius.com/getting-started/import-existing-hosts) |
| T25 | SecureCRT import | Import hosts, groups and credentials from exported settings | [Import](https://docs.termius.com/getting-started/import-existing-hosts) |

### Keys, credentials and trust

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T26 | Keychain | Reuse password, key and certificate records across hosts | [Keychain model](https://docs.termius.com/getting-started/what-is-termius#termius-keychain) |
| T27 | Identities | Store a username, password and key together for reuse | [Identities](https://docs.termius.com/keychain/identities) |
| T28 | Key generation | Ed25519, ECDSA, RSA and ML-DSA | [Keys](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T29 | Import keys and certificates | Add existing keys and SSH certificates to Keychain | [Keys](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T30 | Passphrase | Protect a key with a passphrase and optionally remember it | [Keys](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T31 | Public key installation | Export to the server’s `authorized_keys` and link the key to a profile | [Keys](https://docs.termius.com/keychain/ssh-keys-and-certificates) |
| T32 | FIDO2 | Nonresident hardware keys, user presence and PIN. USB and NFC support depend on the device | [FIDO2](https://docs.termius.com/keychain/ssh-keys-and-certificates#fido2-keys) |
| T33 | Windows Hello | Biometric SSH key in the TPM. The private key stays on the device | [Biometric keys](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T34 | Apple Secure Enclave | Biometric keys with system confirmation on macOS, iOS and iPadOS | [Biometric keys](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T35 | Android biometric keys | Generate and use a device-bound key through biometric authentication | [Keys](https://docs.termius.com/keychain/ssh-keys-and-certificates#biometric-keys) |
| T36 | Known Hosts | Save the server public key and check it on subsequent connections | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T37 | Password suggestions | Offer a saved Identity when a password prompt is recognized | [Identities](https://docs.termius.com/keychain/identities) |
| T38 | Selective secret sync | Disable sync of personal keys and identities while continuing to sync other data | [Key sync](https://docs.termius.com/keychain/sync-of-keys-and-passwords) |

For T28–T35, the Keychain article does not specify a plan for each action on every OS. The Windows page lists Keychain, certificates, FIDO2, Hello and SSH ID as free. [Windows terms](https://termius.com/free-ssh-client-for-windows).

### SSH ID and cryptography

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T39 | SSH ID | Generate a separate set of keys per device. Requires a Termius account | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T40 | Public handle | Publish public keys through sshid.io. Private keys stay on the device | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T41 | SSH ID devices | Signing out removes device keys from the profile. Previously copied entries may remain in a server’s `authorized_keys` | [SSH ID](https://docs.termius.com/ssh-id-passkeys-for-ssh/what-is-ssh-id) |
| T42 | Post-quantum key exchange | Hybrid `mlkem768x25519-sha256` and ML-KEM variants | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |
| T43 | ML-DSA | User and host keys at levels 44, 65 and 87. Requires server support | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |
| T44 | PQC compatibility | Negotiate with the server and fall back to shared classical algorithms. PQC can be disabled for compatibility | [PQC](https://docs.termius.com/security/post-quantum-cryptography) |

The catalog excludes MultiKey. The vendor announced its retirement after October 15, 2026 and recommended moving to SSH ID or another method. [Changelog](https://docs.termius.com/changelog/desktop).

### Terminals, workspaces and commands

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T45 | Tabs | Local and remote sessions in one window | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T46 | Workspaces | Multiple connections in one desktop workspace | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T47 | Split view and focus mode | Show panes side by side or one main terminal with a list of the others | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T48 | Workspace templates | Save connections, tab names and layout | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T49 | Directory and current command | Templates track and restore this state only when Autocomplete is active | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T50 | Broadcast input | Send the same input to all active terminals in a workspace | [Workspaces](https://docs.termius.com/terminal/workspaces) |
| T51 | Autocomplete | Suggest history entries, snippets, paths and arguments | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T52 | Shell integration | Detect directory, prompt, history and current command. Local bash/zsh and remote bash with OpenSSH 7.2+ | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T53 | Additional SSH channels | Read paths and history through `exec` for suggestions. A restricted server may disconnect | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T54 | AI command generation | Turn a text description into a command | [Windows](https://termius.com/free-ssh-client-for-windows) |
| T55 | Snippet library | Label commands and scripts, group them into packages and insert or execute them from the sidebar | [Snippets](https://docs.termius.com/terminal/snippets) |
| T56 | Multi-execution | Run a snippet on multiple hosts | [Snippets](https://docs.termius.com/terminal/snippets) |
| T57 | Startup snippets | Run snippets at login, including through group settings. Pro on Windows | [Snippets](https://docs.termius.com/terminal/snippets), [Windows plan](https://termius.com/free-ssh-client-for-windows) |
| T58 | Snippet suggestions | Search by name or script contents while typing | [Autocomplete](https://docs.termius.com/terminal/autocomplete-and-shell-integration) |
| T59 | AI snippet generation | Generate a script from a description in the desktop editor | [Snippets](https://docs.termius.com/terminal/snippets) |
| T60 | Terminal types | The changelog confirms Linux and VT100 options | [Changelog](https://docs.termius.com/changelog/desktop) |

Autocomplete excludes PowerShell and CMD. SSH shell integration uses extra `exec` channels and recommends `MaxSessions` of at least two. Account for these extra server operations when comparing with Tero. [Autocomplete limitations](https://docs.termius.com/terminal/autocomplete-and-shell-integration#known-limitations--system-requirements).

### Files and SFTP

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T61 | Two panes | On desktop, either pane can show a local or remote filesystem | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T62 | Transfers | Transfer between panes, from a file manager, through the context menu or between selected servers | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T63 | Navigation | Refresh folders, show hidden files and type paths on desktop | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T64 | Desktop editing | Download a temporary copy, open an external editor, detect changes and offer to upload | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T65 | Editor associations | Remember an application for each file type | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T66 | Mobile SFTP | Multiple tabs, file and directory transfers, progress, errors and conflict handling | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T67 | Mobile editing | Download, edit and upload on iOS. Android also launches a selected terminal editor | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp#edit-files) |
| T68 | Removing transfers | On iOS, removal deletes the device copy. On Android, it removes the list entry | [SFTP](https://docs.termius.com/organize-and-connect-to-hosts/managing-files-with-sftp) |
| T69 | Starting SFTP path | No direct client setting was documented. The FAQ describes a server-side workaround | [FAQ](https://docs.termius.com/help-center/faq/how-to-set-a-default-sftp-path) |

The article leaves directory synchronization, integrity checks on resume, mounted SFTP drives, file comparison and direct transfers between servers without client relay unconfirmed. A two-pane interface alone cannot establish these capabilities.

### Logs and shared sessions

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T70 | Session logs | Automatically record SSH, Telnet, serial and local terminals. Mosh is excluded | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T71 | Latest log | Keep the latest session for each host by default. A new one replaces it | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T72 | Bookmarks | Pin selected logs to retain them | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T73 | Log viewer | Desktop tab, vault filter, sorting and workspace integration | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T74 | Mobile recording | iOS and Android record and sync sessions. Playback is available on desktop | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| T75 | Shared logs | Vault members can read logs. Editors manage bookmarks and comments. Viewers can read them | [Team logs](https://docs.termius.com/team-collaboration/team-session-logs) |
| T76 | Vault logging | Toggle logging per vault. Disabling it permanently deletes existing logs | [Team logs](https://docs.termius.com/team-collaboration/team-session-logs) |
| T77 | Multiplayer | Invite others into a live terminal. One participant controls input at a time | [Multiplayer overview](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal) |
| T78 | Multiplayer transport | The vendor describes WebRTC, encryption between participants and server signaling. No SSH server installation required | [Multiplayer overview](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal) |
| T79 | Multiplayer attribution | The owner records the session. Guests have no separate log. The log cannot reliably attribute individual commands | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |

A terminal transcript alone cannot establish a full administrative audit trail. The Team logs article calls records immutable but also describes deleting them by disabling logging. Check retention, export, administrative privileges and deletion rules separately. [Team logs](https://docs.termius.com/team-collaboration/team-session-logs).

### Vaults, teams and accounts

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T80 | Vaults | Encrypt hosts, groups, keys, snippets, tunnel rules and known hosts | [Vault model](https://docs.termius.com/getting-started/what-is-termius#vaults) |
| T81 | Offline copy | Keep a local encrypted copy. SSH connects directly to the infrastructure | [Compliance](https://docs.termius.com/security/compliance) |
| T82 | Vault sharing | Personal vault, shared Team vault and additional team vaults | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| T83 | Vault roles | Can edit and Can view. Viewers may still connect and run snippets | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| T84 | Team management | Invite and remove members, grant access, transfer ownership and require 2FA | [Team Management](https://docs.termius.com/team-collaboration/team-management) |
| T85 | SAML SSO | External identity provider, WorkOS and enforced SSO. An encryption password is still required | [SSO](https://docs.termius.com/administration/saml-sso) |
| T86 | Account 2FA | TOTP/Authy for email and password sign-in. No separate Termius 2FA prompt for Apple, Google or SAML sign-in | [Account Management](https://docs.termius.com/administration/account-management#manage-two-factor-authentication-2fa) |
| T87 | Vault encryption | The vendor describes Argon2id, SRP6a, individual vault keys and encryption before sync | [Encryption overview](https://docs.termius.com/security/encryption-overview) |
| T88 | Local mode | The FAQ describes account-free use after signing out. Fresh installations prompt for sign-in or registration | [Account FAQ](https://docs.termius.com/help-center/faq/why-am-i-required-to-create-an-account) |

Disabling secret sync applies to the personal vault. Other data continues to sync under an active subscription. Signing out clears local data, including unsynced keys. A shared host can require each member’s own credentials. [Key sync](https://docs.termius.com/keychain/sync-of-keys-and-passwords).

The encryption details are vendor claims. This review included no cryptographic audit. The article describes a desktop `localStorage` fallback for the key when the system Keychain is unavailable. Losing the encryption password can prevent access to data. [Encryption overview](https://docs.termius.com/security/encryption-overview).

### Integrations and mobile use

| ID | Feature | Behavior and requirements | Sources |
|---|---|---|---|
| T89 | AWS | Pro and above. Refresh an EC2/Lightsail group and import addresses and tags. API keys stay local | [AWS](https://docs.termius.com/integrations/aws) |
| T90 | DigitalOcean | Pro and above. Refresh a Droplets group. The read-only token stays local | [DigitalOcean](https://docs.termius.com/integrations/digitalocean) |
| T91 | Azure | Pro and above. Refresh a group of VMs with public IPs. Integration secrets do not sync | [Azure](https://docs.termius.com/integrations/microsoft-azure) |
| T92 | Ansible and API Bridge | The official Ansible role imports, updates and removes hosts and groups through a deployed API Bridge | [Role repository](https://github.com/termius/ansible-role-api-bridge) |
| T93 | Mobile input | Cursor and selection gestures, extra keys, volume button settings, external keyboards and remapping | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal) |
| T94 | Mobile AI and dictation | AI and Paste modes, selection as context, request history and editing before execution. The widget can be hidden | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal#ai-widget-and-voice-typing) |
| T95 | Mobile commands and appearance | Snippets, history and themes. The article primarily covers iOS and iPadOS. Android parity needs separate checks | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal) |
| T96 | Pasting files into a mobile terminal | The documented iOS flow uploads an image or file over SFTP to a unique path in `/tmp` and inserts that path at the prompt | [Mobile terminal](https://docs.termius.com/terminal/mobile-terminal#paste-images--files) |

The pricing table also lists Vanta, approved domains, custom retention, SLAs, an admin console and negotiated billing. Its text did not establish precise limits or plan coverage, so these items remain outside the confirmed catalog. [Plan comparison](https://termius.com/pricing).

Ansible updates overwrite profile edits made in Termius. Inventory groups map differently from nested Termius groups. The role offers groups or tags. Availability of the public role does not establish access to the Bridge service on every plan. [Ansible role](https://github.com/termius/ansible-role-api-bridge).

## Termius limitations and conflicting sources

| Area | Finding | Source |
|---|---|---|
| macOS and Linux stores | Mac App Store and Snap builds omit Local Terminal and local SFTP storage. The vendor recommends downloading directly | [Download](https://docs.termius.com/getting-started/download-termius) |
| Microsoft Store | Serial requires the installer from the vendor’s site | [Serial troubleshooting](https://docs.termius.com/help-center/troubleshooting/serial-connections-dont-work-on-microsoft-windows-store-builds) |
| Interface language | The FAQ listed English only, with no timeline for other languages | [Localization FAQ](https://docs.termius.com/help-center/faq/can-termius-be-localized-to-other-languages) |
| iOS and iPadOS background use | The OS can suspend the app after roughly 20–30 seconds and interrupt tunnels. tmux keeps the server shell alive but cannot preserve a client tunnel | [Background FAQ](https://docs.termius.com/help-center/faq/how-can-i-keep-termius-sessions-alive-in-the-background-on-ios-ipados) |
| Android background use | Battery optimization may stop SSH and tunnels | [Android troubleshooting](https://docs.termius.com/help-center/troubleshooting/port-forwarding-or-ssh-connections-stop-working-when-switching-apps-on-android) |
| Local use without an account | The FAQ allows this, but the first-run guide describes signing in. Initial setup without registration was not tested | [Account FAQ](https://docs.termius.com/help-center/faq/why-am-i-required-to-create-an-account) |
| Free storage | A local vault exists. An introduction to synced personal vaults does not establish free sync | [Plans](https://termius.com/pricing), [Sync](https://docs.termius.com/keychain/sync-of-keys-and-passwords) |
| SAML | Documentation calls it a Business add-on. The pricing page includes it in Enterprise. This review follows the commercial page for Enterprise | [SSO](https://docs.termius.com/administration/saml-sso), [Pricing](https://termius.com/pricing) |
| Can view | Prevents catalog edits while still allowing server commands. SSH access can include writes | [Team vaults](https://docs.termius.com/team-collaboration/team-vaults) |
| Multiplayer | The owner holds the log. It cannot reliably identify who entered every command | [Session logs](https://docs.termius.com/organize-and-connect-to-hosts/session-logs) |
| Education benefits | GitHub Education requires verified status and account linking. Duration and exact benefits were unconfirmed | [Education FAQ](https://docs.termius.com/help-center/faq/how-can-i-get-termius-for-free-with-github-student-developer-pack) |

This study could not confirm a built-in X server, an RDP/VNC client, self-hosted Termius cloud, key checks at every hop, deleted vault recovery, complete secret export, AI quotas, AI provider or context retention, FIDO2 coverage across OS and device combinations, or precise Multiplayer limits. The Windows page explicitly listed X11 and RDP/VNC as unavailable. Check these requirements in the specific build you plan to use. [Windows](https://termius.com/free-ssh-client-for-windows).

## Other clients, platforms and licenses

**Unverified** indicates insufficient documentation. Free use, source availability and account requirements are independent. Rows describe products as a whole. Individual features may require another edition or an additional service.

| Product | Platforms | Distribution and limits | Documented use and sources |
|---|---|---|---|
| MobaXterm | Windows | Free Home edition with up to 12 sessions, 2 SSH tunnels and 4 macros. Pro at USD 69 or EUR 49 per user, perpetual with 12 months of updates | SSH, SFTP, X11, RDP/VNC and Unix tools in one application. [Features](https://mobaxterm.mobatek.net/features.html), [Editions](https://mobaxterm.mobatek.net/download.html) |
| Tabby | Windows, macOS, Linux and a web version | MIT. Separate plugins. The author cautions about memory usage | Terminal, SSH/Telnet, serial, pane splits, saved tabs and a secret store. [README](https://github.com/Eugeny/tabby) |
| SecureCRT | Windows, macOS and Linux. Separate iOS product | Desktop USD 119, SecureFX bundle USD 129. Perpetual with one year of support and updates | SSH, terminal emulation, sessions, scripting and logging. [Features](https://www.vandyke.com/products/securecrt/features.html), [Prices](https://www.vandyke.com/pricing/index.html) |
| Royal TS / TSX | Windows and macOS. TSi on iOS, TSD on Android | Free for one open document and two open connections with unlimited saved objects. Paid plans from EUR 65, subscription or perpetual | Multi-protocol connection catalog, credentials, tasks and Secure Gateway. [Features and editions](https://www.royalapps.com/ts/win/features) |
| PuTTY | Primarily Windows. Unix variants differ | Free, MIT | SSH/Telnet/serial and separate PSCP, PSFTP, Plink, Pageant and PuTTYgen tools. [Official manual 0.85](https://the.earth.li/~sgtatham/putty/0.85/htmldoc/) |
| WindTerm | Windows, macOS, Linux | Free for commercial and personal use. Partially open source, with published project code under Apache-2.0 | SSH/SFTP/SCP, local shells, Telnet/serial and tmux. [README](https://github.com/kingToolbox/WindTerm) |
| WezTerm | Windows, macOS, Linux, FreeBSD, NetBSD | Public source. Binary license terms were outside the review | GPU-rendered terminal, built-in SSH and a multiplexer. [Features](https://wezterm.org/features.html), [Project](https://github.com/wezterm/wezterm) |
| Bitvise SSH Client | Windows | Free for all uses, including organizations | Terminal, SFTP, tunnels and CLI tools. [Product](https://bitvise.com/ssh-client) |
| OpenSSH | Unix-like systems. Optional component on Windows 10 1809+ and Server 2019+ | Free and open source, commercial use allowed | SSH, SCP/SFTP, agent, keys and file-based configuration. [Features](https://www.openssh.org/features.html), [Windows distribution](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh-overview) |
| WinSCP | Windows | Free and open source. Store terms unverified | File transfers via SFTP, SCP, FTP, WebDAV and S3. [Introduction](https://winscp.net/eng/docs/introduction) |
| Remmina | Linux | Free, open source and copyleft | Remote connections through SSH, RDP, VNC, SPICE, X2Go and HTTP plugins. [Official website](https://remmina.org/) |
| Remote Desktop Manager | Windows, macOS, Linux, iOS and Android | Free for individual use, including commercial work. Team and shared vaults separate. Platform parity unverified | Connection and secret catalog with local, self-hosted or cloud storage. [Product](https://devolutions.net/remote-desktop-manager/), [Connections](https://devolutions.net/remote-desktop-manager/features/remote-connection-management/) |
| Xshell / Xftp | Windows | Xshell USD 119, Plus with Xftp USD 139. Perpetual with one year of maintenance. Free for noncommercial personal or educational use only | SSH/Telnet/serial/RDP, automation and file operations. Xftp is a separate product. [Product](https://www.netsarang.com/en/xshell/), [Free edition terms](https://www.netsarang.com/en/free-for-home-school/) |
| XPipe | Windows, macOS and Linux on x64 and Arm64 | Free Community plan. Homelab USD 5/month or 40/year. Professional USD 10/month or 80/year | Connection manager, file browser and external terminal launcher. [Features](https://xpipe.io/), [Pricing](https://xpipe.io/pricing), [Platforms](https://xpipe.io/download) |
| iTerm2 | macOS. Separate Buddy app for iPhone and iPad | Price and licensing unconfirmed on the features page | Terminal with tmux, shell and SSH integration and a Python API. Buddy controls Mac sessions from a phone or tablet. [Features](https://iterm2.com/features.html) |
| Windows Terminal | Windows | Distributed separately from SSH implementations. Licensing outside this review | Host for console programs with tabs, panes and GPU rendering. [Microsoft Learn](https://learn.microsoft.com/en-us/windows/terminal/) |
| Blink Shell | iOS and iPadOS | Two-week trial, then USD 19.99/year. Advertised as open source | SSH/Mosh, local Unix commands, SFTP, Files integration, keyboards and sync. [Website](https://blink.sh/) |
| ConnectBot | Android | Open source, Apache-2.0. Multiple APK variants | SSH client. The README distinguishes main/alpha from the maintained branch. An SFTP dependency alone cannot confirm a file manager. [Repository](https://github.com/connectbot/connectbot) |

## Feature comparison

CLI means a command or standalone utility. A plugin requires separate installation. Some listed features may require payment.

| Product | Sessions and workspace | Files | Routing and remote displays | Automation and sharing | Sources |
|---|---|---|---|---|---|
| MobaXterm | Saved sessions and tabs | Automatic SFTP panel, external or integrated editor | SSH gateway, tunnels, built-in X server, RDP/VNC/XDMCP | Multi-execution, macro recording, master password | [Features](https://mobaxterm.mobatek.net/features.html) |
| Tabby | Saved tabs, nested splits | Zmodem, web SFTP and SFTP tab plugin | Jump hosts, port and X11 forwarding, Pageant and OpenSSH agents | Login scripts. Plugins for recording, quick commands and configuration sync | [README](https://github.com/Eugeny/tabby) |
| SecureCRT | Session manager and layout snapshots | SFTP tab and drag and drop. SecureFX separate | Port and dynamic forwarding, multiple SSH authentication options | Python, recorder, file logging and rotation. ActiveX on Windows only | [Features](https://www.vandyke.com/products/securecrt/features.html) |
| Royal TS / TSX | Connection documents, tabs and panes | FTP/SFTP/SCP/S3 | Secure Gateway, RDP/VNC/Web, hypervisor integrations | Command and Key Sequence Tasks, Dynamic Folders, shared documents with personal credentials | [Features](https://www.royalapps.com/ts/win/features) |
| PuTTY | Saved settings per session | Standalone PSCP and PSFTP command-line tools | Proxies, X11 and port forwarding, serial | Plink for scripting, Pageant, PuTTYgen and file logging | [Manual](https://the.earth.li/~sgtatham/putty/0.85/htmldoc/) |
| WindTerm | Panes, sessions, tmux integration | Built-in SFTP/SCP and local manager | ProxyCommand/ProxyJump, SSH agent, X11, local, remote and dynamic forwarding | Login automation and X/Y/Zmodem | [README](https://github.com/kingToolbox/WindTerm) |
| WezTerm | Panes, tabs, local and remote multiplexing | Graphical SFTP unconfirmed | Built-in SSH, partial ssh_config support, ProxyCommand and serial | Lua configuration, CLI, recording and replay. Persistent remote multiplexing requires remote WezTerm | [Features](https://wezterm.org/features.html), [SSH](https://wezterm.org/ssh.html) |
| Bitvise | Terminal and connection profile | Graphical SFTP, CLI, resume and drive mapping | SSH jump proxy, SOCKS/HTTP CONNECT, Unix socket and RDP forwarding | `sftpc`, `sexec`, `stnlc`, .NET and PowerShell | [SSH Client](https://bitvise.com/ssh-client) |
| OpenSSH | Text configuration profiles. Panes depend on the terminal | SFTP CLI and server subsystem | Jump hosts, local, remote, dynamic, X11 and agent forwarding | CLI tools and external scripts. Graphical vault unconfirmed | [Features](https://www.openssh.org/features.html), [ssh(1)](https://man.openbsd.org/ssh) |
| WinSCP | Saved sites, Commander and Explorer views | Directory sync, editor, SFTP/SCP/WebDAV/S3 | PuTTY and Pageant integration | CLI, batch and .NET assembly, master password and portable configuration | [Introduction](https://winscp.net/eng/docs/introduction) |
| Remmina | Multi-protocol profiles | SFTP details unconfirmed | SSH/RDP/VNC/SPICE/X2Go/HTTP and plugins | Kiosk and multiple monitors. Shared vault unverified | [Website](https://remmina.org/) |
| Remote Desktop Manager | One catalog for multiple connection types | FTP/FTPS/SFTP | SSH/RDP/VNC, VPN and external tools | Team vault credentials and access controls. PAM, recording and audit require separate configuration | [Product](https://devolutions.net/remote-desktop-manager/), [Connection management](https://devolutions.net/remote-desktop-manager/features/remote-connection-management/) |
| Xshell | Session and tab management, tab groups and authentication profiles | SFTP/FTP, File Manager. Xftp separate | Jump proxy, port, dynamic and X11 forwarding, RDP | VB/JScript/Python, recorder, triggers, Quick Commands, Compose Pane and broadcast | [Full list](https://www.netsarang.com/en/xshell-all-features/) |
| XPipe | Hierarchical catalog, external terminal | File browser and local editors | SSH config, agents, jumps, tunnels, VNC, RDP launcher, containers and VMs | Scripts, templates, init scripts and sync through a user-managed Git remote. Advanced features vary by plan | [Website](https://xpipe.io/), [Pricing](https://xpipe.io/pricing) |
| iTerm2 | Split panes, profiles, restoration, native tmux | Transfers via `it2ssh` | Integration over SSH | Python API, triggers, Composer, global search and instant replay | [Features](https://iterm2.com/features.html) |
| Windows Terminal | Program profiles, tabs, panes and movable tabs | Depends on the CLI client | Depends on the SSH client | Custom actions, shortcuts and layout launch options | [Overview](https://learn.microsoft.com/en-us/windows/terminal/) |
| Blink Shell | Mobile terminal and external keyboard | SCP/SFTP and Files integration | SSH/Mosh, local tunnels, ProxyCommand and ssh-agent | Unix CLI, device sync and Code integrations | [Website](https://blink.sh/) |
| ConnectBot | Android SSH terminal | User-facing file manager unverified | Tunnel options unverified | Open source. Distinguish stable and alpha features | [README](https://github.com/connectbot/connectbot) |

## Differences that affect workflows

1. **Terminal and connection management.** Windows Terminal hosts console applications. WezTerm also provides SSH and multiplexing. XPipe starts a terminal of your choice. SSH can work independently of a built-in cloud catalog. [Windows Terminal](https://learn.microsoft.com/en-us/windows/terminal/), [WezTerm SSH](https://wezterm.org/ssh.html), [XPipe](https://xpipe.io/).
2. **X11 on Windows.** MobaXterm bundles an X.org server. Tabby, WindTerm and OpenSSH document X11 forwarding, which still requires an X server. [MobaXterm](https://mobaxterm.mobatek.net/features.html), [Tabby](https://github.com/Eugeny/tabby), [WindTerm](https://github.com/kingToolbox/WindTerm), [OpenSSH](https://www.openssh.org/features.html).
3. **Restoring a session.** A saved layout cannot guarantee process survival. Standard WezTerm SSH tabs close on disconnect. Remote multiplexing handles persistence separately. Termius templates describe restoring directories and commands. Test each behavior separately from reconnecting. [WezTerm SSH](https://wezterm.org/ssh.html), [Termius Workspaces](https://docs.termius.com/terminal/workspaces).
4. **Input and collaboration.** For broadcast, verify the recipients. For group execution, check the script and individual exit codes. For shared terminals, check who controls input. Termius documents all three. [Workspaces](https://docs.termius.com/terminal/workspaces), [Snippets](https://docs.termius.com/terminal/snippets), [Multiplayer](https://termius.com/blog/from-chaos-to-clarity-reimagining-real-time-collaboration-in-the-terminal).
5. **SFTP depth.** WinSCP documents directory synchronization and a .NET API. Bitvise documents drive mapping and resume. Verify these operations individually in other clients. [WinSCP](https://winscp.net/eng/docs/introduction), [Bitvise](https://bitvise.com/ssh-client).
6. **Sharing credentials.** Royal TS can share a connection document while keeping personal credentials separate. Termius can require individual credentials for a shared host. XPipe uses a user-managed Git remote. Check exactly which fields leave each device. [Royal TS](https://www.royalapps.com/ts/win/features), [Termius sync](https://docs.termius.com/keychain/sync-of-keys-and-passwords), [XPipe](https://xpipe.io/).
7. **Commercial use.** Termius Starter and Bitvise allow commercial use. Xshell and Xftp Free restrict use to noncommercial personal or educational purposes. MobaXterm Home limits sessions, tunnels and macros. [Termius](https://termius.com/pricing), [Bitvise](https://bitvise.com/ssh-client), [Xshell Free](https://www.netsarang.com/en/free-for-home-school/), [MobaXterm](https://mobaxterm.mobatek.net/download.html).

## Proposed hands-on comparisons

These are follow-up tests. They describe neither observed defects nor commitments for Tero.

| Scenario | What to record |
|---|---|
| First run offline | Account requirement, access to local profiles and behavior during a cloud outage |
| Trust across two hops | Each server fingerprint, unknown and changed keys, cancellation and retry |
| Authentication | Password, keyboard-interactive, encrypted key, certificate, agent and hardware key. Record which method failed |
| Sessions | 20 profiles, five active terminals, rapid output, long lines, ANSI/Unicode, scrolling and search |
| Disconnection | Wi-Fi loss, network changes, sleep and closing a connecting tab. Distinguish SSH, Mosh and remote multiplexing |
| Files | Independent pane paths, cancellation, conflicts, retries, large and small files, symlinks and filename encodings |
| Remote editing | Local copy location, upload prompt timing, concurrent edits and temporary file cleanup |
| Automation | Preview, recipient selection, partial failure, cancellation, exit codes and unexpected startup execution |
| Logs | Recorded content, sensitive input masking, export, retention, deletion and Multiplayer attribution |
| Privacy | Disabled sync, sign-out and sign-in, shared profile with personal key, AI behavior and backups |
| Accessibility | 100–200% scaling, keyboard, contrast, narrow windows, Russian and English, screen readers |
| Performance | Release build, OS and versions. Combined private working set, idle and streaming CPU usage, output latency |

This study did not evaluate Tero against the checklist. The review does not change project priorities, implementation, pricing or access boundaries.

## Sources and updates

The study uses first-party documentation. Rankings and user reviews were excluded as feature evidence. For an update, revisit pricing, store restrictions and Free labels, then test disputed points on recorded build versions. Start with the documentation index and desktop changelog. [Documentation index](https://docs.termius.com/llms.txt), [desktop changelog](https://docs.termius.com/changelog/desktop).

The main gaps are actual interface behavior, mobile build versions, enterprise limits, audit immutability and full ssh_config compatibility. Resolving them requires separate tests or a vendor response.
