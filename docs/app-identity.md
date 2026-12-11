# App identity: how every app lives beside the others

DraftCraft and SteelCraft are the DEV family, made by DraftCraft Engineering Ventures. CADCraft (ArtCraft) and
SolidCraft (Tangency Labs) belong to other communities and are not DEV apps. The four programs share an ancestry
and are often installed on the same computer. The operating system tells installed apps apart by a handful of names. If two
apps use the same one, the second install replaces, blocks or breaks the first. This happened once: DraftCraft
1.0.0 to 2.2.2 carried CADCraft's Windows installer identity, so installing either removed or refused the other
(#35, fixed in 2.2.3).

`packaging/dev-family.json` lists every identity value of every app, and says which apps are DEV apps (`devApps`) and which
are not (`otherApps`). `cargo xtask test`
(`xtask/src/packaging.rs`) fails when

- two apps list the same value (any kind, case aside);
- a value DraftCraft lists is not used by its packaging files, or its installer has a component GUID the
  table does not list;
- another app's strict identity value appears in DraftCraft's packaging files.

## Keeping the copies equal

Every app has its own copy of `packaging/dev-family.json`, so its guard runs offline. The copies must say the
same: a row added to one and forgotten in another would let two apps share an identity with no guard noticing.
`cargo xtask family` compares this repository's `apps`, `retired` and `copies` with the copy in each repository
listed under `copies` (fetched from its default branch with `gh api`; `self` and the prose of `about` differ
per repository and are ignored, and the order of values in a row does not matter). A sibling that has no copy
yet is skipped. For a change that is not merged yet, compare local files instead:
`cargo xtask family --against ../SteelCraft/packaging/dev-family.json`.

A change to the table lands in every repository together; run the check against each other's branch before the
pull requests are reviewed.

## What identifies an app

| Platform | Names the system uses | Table key |
| --- | --- | --- |
| Windows installer | UpgradeCode; every component GUID; the registry keys the installer writes; ProgIDs; exe name; install folder | `windowsUpgradeCodes`, `windowsComponentGuids`, `windowsRegistryKeys`, `windowsProgIds`, `windowsExe` |
| macOS | bundle id (and the document type ids built from it); app name | `macBundleIds` |
| Linux | desktop-file / Flatpak / Wayland app id; package name (also `/usr/bin/<name>`); MIME package file | `linuxAppIds`, `linuxPackages` |
| Every system | per-user settings folder; control-channel token file; URL scheme | `settingsFolders`, `controlTokenPrefixes`, `urlSchemes` |
| Every system | a port the app opens, or points AI agents at, when nobody names one; the server names its setup writes into AI clients' MCP settings | `defaultPorts`, `mcpServerNames` |

DraftCraft and CADCraft open their control channel only on a port the user names (`--control`), so they list
no `defaultPorts`, and neither writes MCP client settings. SolidCraft and SteelCraft open one by default and
write `<name>` and `<name>-live` entries: if two apps shared a default port or an entry name, an agent set up
for one would reach the other, or setting up one would overwrite the other's entry.

Associating the same *file type* (`.dwg`, `.dxf`) with several apps is normal: each app registers its own ProgID
and the user chooses. Sharing the *app's own name for itself* is not.
An app's *own design format* (SolidCraft's `.sc`, SteelCraft's `.steel`) is between the two: another app may
open it, but only as an alternative (Windows "Open with", macOS `LSHandlerRank` `Alternate`, and on Linux not
in the `.desktop` entry's `MimeType`), so installing it never changes which app a double-click starts.

## When an app is forked or renamed

Do this in the same change that renames it, not later:

1. New UpgradeCode and new component GUIDs (never keep the parent's: Windows treats a package with the parent's
   code as an older or newer copy of the parent). Give it its own install folder and registry keys.
2. New bundle id, Linux app id, package and binary names, settings folder, token prefix and URL scheme.
3. Add its row to `packaging/dev-family.json` here and in every sibling's copy of the file, so each guard knows it,
   and list its repository under `copies`. The new app's own copy of the file has `self` set to its name, and its
   `xtask` carries `family.rs` and a guard test like the ones in `xtask/src/packaging.rs`.
4. Run `cargo xtask test`. A shared value fails with the two app names. Run `cargo xtask family`.
5. Before the first release, install the new app beside each sibling on a Windows machine, both orders, then
   uninstall one and check the other still runs and the Apps list shows both.

Never change an installed app's UpgradeCode afterwards: that is what lets a new version replace an old one.

## When an app's maker changes

The app keeps its UpgradeCode and component GUIDs, so the new version still replaces the old one. Names that
carried the maker change, and whatever the old version left under them is read once, never overwritten:

| Before | Now | What carries over |
| --- | --- | --- |
| bundle id and Linux app id `dev.skryx.draftcraft` | `dev.draftcraft.draftcraft` | The window state and preferences (eframe's storage folder named after the app id, e.g. `%APPDATA%\dev.skryx.draftcraft`) are moved to the new folder at the first start, unless it exists (`adopt_old_folders` in `apps/draftcraft/src/main.rs`; RustDraft's `dev.skryx.rustdraft` is the fallback). The macOS updater replaces a `DraftCraft.app` with either bundle id (`OLD_BUNDLE_IDS` in `crates/ui-egui/src/self_update.rs`). |
| registry key `Software\Skryx Dev\DraftCraft` | `Software\DraftCraft Engineering Ventures\DraftCraft` | The installer reads the desktop-shortcut choice from the new key, else from the old one (`CraftLoadOldOption1*` in `draftcraft.wxs`). Both keys stay in `windowsRegistryKeys`. |

The old bundle id is not in `macBundleIds`, because no packaging file uses it any more (the guard requires
every listed value to be used); no other app may take it.

## What the guard cannot show

- Whether Windows Installer, macOS or a Linux package manager accepts the pair at run time. The guard compares
  names; step 5 above is the real test, and a Windows CI job that installs the latest CADCraft setup beside
  DraftCraft is the open follow-up.
- Computers that still have DraftCraft 2.2.2 or earlier. Those copies carry CADCraft's upgrade code, and
  CADCraft's installer takes them for a newer copy of itself ("a newer version is installed"). Updating DraftCraft
  fixes it: the current installer replaces 1.0.0–2.2.2 through a version-limited `Upgrade` row
  (`retired` in the table, `legacyUpgrade` in `install-policy.json`).
