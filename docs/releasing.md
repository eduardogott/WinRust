# Releases and automatic updates

Installed copies of WinRust update themselves from the GitHub releases of **one** repository, `repo!` in `common/src/repo.rs`, and only
to a release signed with **one** key. The mod store, the app store and the issue links use the same repository. Releases of another
repository, HuhDept/WinRust included, are never installed: the address is not asked, and the signature would not match.

## Set up once

1. **Turn on Actions.** On a fork GitHub keeps them off until you open the repository's *Actions* tab and enable them.
2. **Make the signing key.** In PowerShell; it lands in the clipboard, not on the screen:

   ```powershell
   $b = [byte[]]::new(32); [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b); -join ($b | ForEach-Object { $_.ToString('x2') }) | Set-Clipboard
   ```

3. **Save it** as the repository secret `UPDATE_SIGNING_KEY` (*Settings > Secrets and variables > Actions > New repository secret*) and
   in your password manager. GitHub never shows it again. Whoever has it can sign a program that your PC installs with full rights, so keep it out of chats and files in the repository.

If the key is lost or leaked, make a new one, release, and install that release by hand once on every PC: installed copies trust only the old key.

## Release

*Actions > release > Run workflow*, on `main`, with a version newer than the last one (`v0.9.0`). The workflow

1. builds all programs on GitHub's Windows machine with the public key inside, and runs clippy and all tests;
2. signs the manifest (version and SHA-256 of `WinRust.exe`) and records a build attestation;
3. commits the version to `main`, tags it and publishes the release.

Install the first release by hand. Later ones arrive by themselves within an hour or so; `WinRust.exe autoupdate off` stops that.

Check that an exe came from this repository's source and nowhere else: `gh attestation verify WinRust.exe --repo eduardogott/WinRust`.

`scripts\release.ps1 v0.9.0` does the same from a PC, with the key in `%USERPROFILE%\.winrust\update-signing.key` (the same 64 digits).

## Your own builds

`scripts\build-all.ps1` makes a WinRust without an update key. It installs and works, but takes no released updates: a build of
yours is not replaced behind your back. To let it update, set `WINRUST_UPDATE_KEY` to the public key (`winrust-sign pubkey`) before you build.

## Changes from HuhDept/WinRust

They come only when you merge them (*Sync fork* on GitHub, or `git merge`) and release. Read what changed first.
