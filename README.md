<div align="center">
  <img src="assets/icon.png" width="112" alt="">
  <h1>Copylatch</h1>
  <p><b>Find and paste things you copied on your Mac, even days ago.</b><br>Free and open source · macOS 14 or later · <a href="README.it.md">Italiano</a></p>
  <p><a href="https://github.com/Antka5/Copylatch/releases/latest"><b>Download for Mac</b></a> · <a href="#install">First time opening it?</a></p>
</div>

<p align="center">
  <a href="https://copylatch.antoniocogo.com/#film"><img src="docs/images/trailer-en.webp" width="800" alt="Copylatch finds a train ticket in a screenshot, pastes an address line by line and copies a link from a QR code."></a>
  <br><a href="https://copylatch.antoniocogo.com/#film">Watch with sound</a>
</p>

You copy a link, then copy a phone number. Now you need the link again.

Press **⇧⌘C** (Shift + Command + C) to open your clipboard history. Click the link, then press **⌘V** to paste it. You can also start typing to search.

Copylatch keeps your history on your Mac and [loads only what it needs](docs/comparison.md#why-they-differ). No account, no analytics.

## Try it

- **Find a screenshot.** Type a word from a train ticket you copied, like “platform”. You can even search for the web address in a QR code.
- **Fill in a form.** Copy a name, street and city as three lines of text. Highlight the text with the arrow keys in Copylatch and press **⌥↩** (Option + Return). Press **⌘V** in each field to paste the next line.
- **Reuse a reply.** Press **⌘N** to write it, give it a name and save it with **⌘S**. It stays at the top of the list.
- **Move to a new Mac.** Export your history in **Settings → History** and import it on the other Mac. Move the files themselves separately. You can also import from Maccy.

[All features](docs/features.md) · [Keyboard shortcuts](docs/features.md#shortcuts) · [Release notes](CHANGELOG.md)

<details>
<summary>What’s new and what’s next</summary>

- **0.10** added the option to collect several items and paste them in order. You can also paste as plain text by default.
- **0.11** lets you join text with commas or tabs, filter by email address, phone number or color, and copy a color as hex, RGB or HSL.

**Still in development** (unavailable in 0.11.0)

- [Open an image, file or link with the app you choose](https://github.com/Antka5/Copylatch/pull/218).
- [Save a search](https://github.com/Antka5/Copylatch/pull/216) and sort your history by name or how often you copy something.
- [Save selected text without changing the clipboard](https://github.com/Antka5/Copylatch/pull/220) or insert the current date and time in a saved reply.

[See the roadmap](docs/roadmap.md)

</details>

## Install

1. Download the `.dmg` from the [latest release](https://github.com/Antka5/Copylatch/releases/latest). Open it and drag Copylatch to Applications. It runs on Apple silicon and Intel Macs.
2. Open Copylatch. Apple hasn’t notarized it, so macOS will warn you that it can’t verify the app. Dismiss the warning.
3. **Only if you trust the download**, go to **System Settings → Privacy & Security → Open Anyway** and confirm. [Apple explains the warning](https://support.apple.com/en-us/102445).

<details>
<summary>Verify the download, enable automatic pasting or uninstall</summary>

To check that GitHub built your download from this repository, run this in the download folder with the [GitHub CLI](https://cli.github.com/manual/gh_attestation_verify). Use the name of the file you downloaded.

```bash
gh attestation verify Copylatch-0.11.0.dmg --repo Antka5/Copylatch
```

**Automatic pasting** is optional. Turn on **Paste into the active app** in Settings and click **Allow…**. macOS grants broad control over other apps. Copylatch uses it to press ⌘V. You can always paste manually without this permission.

**Upgrading from ClipStack?** Quit the old app and remove it from Applications. Copylatch keeps your history and settings.

**To uninstall**, go to **Settings → About → Uninstall Copylatch…** and choose whether to delete your data. Dragging the app to the Trash leaves your data on disk.

</details>

## Privacy

**Your history and exported files are unencrypted.** Anyone with access to them can read them. Copylatch can miss passwords, especially those copied from browser extensions. Pause it for the next copy before copying something sensitive.

You can exclude apps from history. You can also delete unpinned items copied or used in the last 5, 15 or 60 minutes, or clear everything except pinned items when you quit.

<details>
<summary>What stays out of history? What connects to the internet?</summary>

- Copylatch skips content marked confidential by an app. In Chrome and similar browsers, it skips copies the browser identifies as coming from the extension window of 1Password, Bitwarden, LastPass, Dashlane, Proton Pass, NordPass, KeePassXC or Enpass. Passwords copied from Safari or Firefox extensions, or from an extension inside a web page, can be saved as ordinary text.
- Copylatch skips copies that Firefox marks as private, and copies from private Safari and Chrome windows when macOS identifies them. A page’s own Copy button in Safari can still save text to history.
- By default, recognized keys, tokens and card numbers appear as dots and stay in memory for ten minutes after last use. Keeping or pinning them saves them to disk.
- History lives in `~/Library/Application Support/Copylatch`. Text recognition runs on your Mac. Copylatch checks GitHub daily for updates unless you turn this off. The check sends no clipboard content.

[More about privacy controls](docs/features.md#privacy) · [Report a security issue privately](SECURITY.md)

</details>

## Build

<details>
<summary>Build the native Mac app from source</summary>

Install [Rust](https://rustup.rs) and the Xcode Command Line Tools (`xcode-select --install`).

```bash
git clone https://github.com/Antka5/Copylatch.git
cd Copylatch
./scripts/bundle.sh
open dist/Copylatch.app
```

</details>

[Contribute](CONTRIBUTING.md) · [Help translate](https://github.com/Antka5/Copylatch/issues/new?template=language.yml) · [How it works](docs/design.md) · [MIT license](LICENSE)
