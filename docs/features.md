# What Copylatch does

[Italiano](features.it.md) · [Shortcuts](#shortcuts) · [Privacy](../README.md#privacy)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/panel-dark.png">
  <img src="images/panel-light.png" width="746" alt="The Copylatch panel, with the preview of a copied image next to it">
</picture>

## Finding

- **Search** that ignores case and accents, and marks the words it finds.
- **Text in images.** The search finds a screenshot by the text in it, and you can copy that text. macOS reads it on your Mac, in a process of its own, closed off from the network and from your history wherever macOS can start its sandbox, and you can turn this off.
- **QR codes in images.** Search for a web address in a QR code or choose **Copy Link** in the preview or menu. The preview shows the first address and how many more there are. Copylatch copies up to 20 different links, one per line, and never opens them. It skips addresses with login credentials. A link like `https://example.org/?password=orchid7` is saved in plain text, just as if you had copied it. Turning on **Hide keys and card numbers** later leaves the links already saved as they are. Turning off **Recognize text to search and copy it** also stops QR recognition. Images already read are left as they are.
- **Quick filters.** Text, images, links and files, or type `app:safari` and `type:image` in the search.
- **Email addresses, colors and phone numbers.** Choose a type from the filter button at the end of the search, or type `type:email`, `type:color` or `type:phone`. Try `type:email app:safari`. These find a single address (also with `mailto:`), a color such as `#FF8800`, or a likely phone number with a leading + or groups of digits. A number like `3331234567` could be an order number, so search for it directly. Choosing a type resets the quick filter to All and keeps your words and date.
- **Search by day.** The same menu offers today, yesterday, the last 7 and the last 30 days. You can also type a date, such as `date:24/12`, and add words to it.
- **Your own texts.** ⌘N writes a new one, such as a reply you send often. Give it a name if you like: it stays with the pinned clips, ready to paste.
- **Back to its place.** Found something? ⌘L empties the search and shows that clip in the whole list, between those before and after it. The list goes by last use, so a clip you have pasted again is next to what you used then. Pinned clips are shown among the pinned ones.
- **Names.** Call a clip "IBAN" or "Office address" with ⌘R, and the list shows that in place of its first words. The search finds both, and what you paste stays the same.
- **Where it came from.** App, date, number of copies and, when the browser provides it, the website.
- **Colors.** Copy a code such as `#FF8800`, `rgb(255, 136, 0)` or `hsl(32, 100%, 50%)` to see the color in the list and larger in the preview. Right-click it and choose **Copy Color As** to switch formats. The opacity stays the same and only the original stays in the history.

## Using

- **Several clips at once.** Choose them with ⌘-click, ⇧-click or ⇧↑ ⇧↓, then click one of them to paste them together, in the order you chose them. Texts and links go one under the other, images and files as files copied together in Finder. The two sorts do not mix.
- **Join text with a separator.** Select several texts or links and open their menu to join them with a space, comma, tab or empty line. **Save as One Pinned Clip** joins them with newlines and keeps the result for later.
- **Or one by one.** Choose them and press ⌥↩: each ⌘V pastes the next one, so you can fill in a form without going back to the panel. Here texts, images and files do mix. A number next to the menu bar icon says how many are left.
- **Paste one line at a time.** Select a text with 2 to 999 nonblank lines and up to 1 MB of plain text, then press ⌥↩ or choose **Paste Line by Line**. If **Paste into the active app** is on and permitted, the first line is pasted when you start. With ⌘⌥↩ it waits for the first ⌘V. Each ⌘V gives the next line as plain text. If `!` appears next to the count, choose **Go to the Next One** or **Stop Pasting One by One** from the icon or gear menu.
- **Collect, then paste in order.** Choose **Collect to Paste in Order** from the menu, copy what you need in any app, then choose **Paste in Order**. Each ⌘V pastes the next one. While you collect, a number with a plus counts the copies and ⌘V still pastes the last one. You can give it a shortcut in Settings.
- **Use a clip once.** Right-click an unpinned clip and choose **Paste and Delete** or **Copy and Delete**. It leaves the history without Undo and stays available to paste until the next copy. If you copy something else before pasting it, the clip is gone. For files, only the history entry is deleted.
- **Fix it first.** ⌘E opens a text or a link in a small window. Correct it, then paste it or save it in place of the old one.
- **Images** grow when you point at them, and can be dragged into other apps or saved as files.
- **Share** a clip with AirDrop, Messages, Mail and the other apps in the share menu of macOS: right-click it and choose **Share…**
- **Open With.** Right-click one picture, file or link to choose an app. With VoiceOver, press ⌃↩ to open the clip menu and reach the submenu. Copylatch gives the app a copy of the picture. To keep your changes, save them somewhere else. For files, the app opens them where they are, as in Finder.
- **No permissions.** Choosing a clip copies it, with or without formatting, and you paste it. It can also paste by itself, if you turn that on.
- **No icon in sight?** Open Copylatch again from Finder or Spotlight, and the panel opens.

<img src="images/demo.gif" width="800" alt="Typing “platform” in Copylatch finds a picture of a train ticket, which is pasted into a note. Then three clips are chosen together and pasted one by one into a form">

## Keeping

- **Add without copying.** Select text in another app and choose **Services → Add to Copylatch**. It saves plain text and leaves the clipboard alone. If the text is already in your history, its existing formatting and details stay. It works during a pause. Copylatch declines the request if the app in front is excluded, including through **Never Save from**. It also declines selections that macOS marks as private.
- **Coming from Maccy?** Bring its history with you, from the empty panel or from **Settings → History**: dates, pinned clips, their names and images. What Copylatch would not save stays out, and Maccy keeps everything.
- **A backup or a new Mac.** In **Settings → History**, export a `.copylatch` file and import it again. It keeps text with its formatting, images, dates, names and the order of pinned clips. For copied files it keeps their locations and any text or picture copied with them. Move the files themselves separately. Take your settings too, from **General**.
  - **Anyone with the file can read it.** Deleted clips and hidden keys and card numbers stay out. A key you chose to keep can be in it.
  - Import adds to your history. Clips you already have can gain a missing name or pin. This Mac decides what to save, which apps to ignore and which keys to hide. Pinned clips can include keys and have no age or space limit. Copylatch tells you how many clips it left out.
- **Pinned clips** stay at the top, in the order you like: drag them up or down. Click their title to fold them away.
- **Limits by time and space.** You choose how many days to keep text, images and files, each on its own, and one maximum size for all of them. Pinned clips never expire.
- **Clear when quitting.** Turn it on in **Settings → History**, and only pinned clips stay when you quit, log out or shut down. A crash or an update of Copylatch clears nothing. If the disk cannot be written at that moment, it tries again the next time you quit. Off at first.
- **Deleted by mistake?** ⌫ deletes the selected clips without asking, and ⌘Z brings them back, one deletion after the other, until the panel closes. It also takes back a pin that put a clip out of sight.
- **Pause.** For the next copy only, for 15 minutes, for an hour, until tomorrow morning or until you resume. Unless you chose the last one, it starts saving again by itself.

## Privacy

- **Keys in links.** With key hiding on, if a link in formatted text contains a key, Copylatch saves only the plain text. It checks HTML and RTF up to 1 MB each.
- **Private windows.** Copylatch skips copies that Firefox marks as private. In Safari and Chrome it skips copies from private windows when macOS reports them. A page’s Copy button in Safari can still put text in the history.
- **Leave an app out.** Right-click a clip and choose **Never Save from** and the name of its app. The settings have the list. You can also delete its unpinned clips. The app of the last copy counts. ⌘Z undoes both actions while the panel is open. If you add the app in Settings, hidden clips go immediately and Copylatch asks whether to delete the other unpinned clips.
- **Delete the Last** in the menu bar lets you remove unpinned clips copied or used in the last 5, 15 or 60 minutes. Check the count before confirming. You can’t undo this. Clips still arriving when the question appears stay out of the count and may appear later. The clipboard itself isn’t cleared.

## Making it yours

- **Plain text by default.** Turn on **Remove formatting from texts** in General, and the texts you choose arrive without their fonts and colors. Hold ⇧ to keep them. Links, images and files stay as they are. Off at first.
- **Figma objects.** A shape without words appears as **Figma**. Choosing the clip keeps the object even when you remove formatting by default.
- **Your look.** Light, dark or like the Mac, with the color, the lines per clip and the text size you prefer. The settings show a sample while you choose.
- **A panel that fits.** Drag it by any empty spot to move it, or by an edge to resize it, and it opens that way from then on. A button takes it back to its usual place and size.
- **Quiet.** The menu bar icon blinks when something is saved, or when you choose a clip. If something cannot be saved it turns into a warning, and its menu says what. Sound and notifications are there, off by default. If you like sounds, choose one from a menu of nine, all short. Pasting several clips one by one, another sound tells you that you have reached the last.
- **Ten languages:** English, Italian, German, Spanish, French, Brazilian Portuguese, Dutch, Polish, Japanese and simplified Chinese. Copylatch follows your Mac, or you choose one in the settings. You can [help with a translation](https://github.com/Antka5/Copylatch/issues/new?template=language.yml), or propose another language.
- **VoiceOver.** The arrows read each clip, a search says how many there are, and every row offers what can be done with it.
- **Settings that move.** Export them to a file and import them again, on this Mac or another one.
- **Updates.** Once a day it looks for a new version and offers it: install, skip or decide later. You can also check by hand, or turn the daily check off.

## Shortcuts

| Keys | Action |
| --- | --- |
| ⇧⌘C | Open or close Copylatch. You can change it in the settings |
| ⇧⌘C, C, C… | As with ⌘Tab: keep ⇧⌘ down and press C again to go back one copy at a time, then let go to choose. ⎋ closes without choosing |
| ↑ ↓ | Move |
| ↩ | Copy, or paste if you turned that on. With nothing selected, it uses the first clip |
| ⇧↩ | The same, as plain text |
| ⌘-click | Choose one more clip, or take it back |
| ⇧-click | With some chosen, add all those up to there. With none, the same as ⇧↩ |
| ⇧↑ ⇧↓ | Choose one more clip above or below, or go back |
| ⌥↩ | Paste the chosen clips one by one, or the lines of one text. With several clips, use ⇧ to switch between plain and formatted text |
| ⌘C | Copy without pasting |
| ⌘1 … ⌘9 | Choose one of the first nine clips |
| ⇥ | Next filter |
| ⌘E | Edit a text or a link. In its window, ⌘↩ pastes it and ⌘S saves it |
| ⌘N | Write a new text. In its window, ⌘↩ or ⌘S saves and pins it |
| ⌘P | Pin or unpin, also several clips |
| ⌘R | Rename. Return keeps the name, Escape does not, and an empty one brings the title back |
| ⌘L | With a search or a filter, show the selected clip in its place in the whole list |
| ⌥⌘↑ ⌥⌘↓ | Move a pinned clip up or down |
| ← | On a pinned clip, fold the pinned ones under their title. → or ↩ there shows them again |
| ⌘S | Save the image |
| ⌘O | Open the link or the source page |
| ⌫ or ⌘⌫ | Delete the selected clip or clips. With text in the search, ⌫ always deletes the text, and so does ⌘⌫ while you type |
| ⌘Z | Undo the last deletion, also several times, until the panel closes |
| ⌃↩ | Open the menu of the clip, as a right click does |
| ⌘, | Settings |

The bottom of the panel shows the most useful ones at each moment, and the right-click menu of a clip shows the keys of its actions.

The gear in the panel opens a menu to write a new text, collect copies, check for updates, change the settings, quit Copylatch or stop pasting one by one. Right-click the menu bar icon to do the same, pause Copylatch or clear the history.
