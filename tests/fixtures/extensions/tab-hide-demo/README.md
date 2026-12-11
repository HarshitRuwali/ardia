# Tab Hide Demo

A minimal extension for `chrome.tabs.hide()` / `chrome.tabs.show()` (`engine/patches/chromium-extension-tabs-hide.patch`).

Load it from Settings › Extensions › Load Unpacked, pin it, and open its popup:

- **Hide** on a row hides that tab: it leaves the sidebar but stays open and loaded. Pinned, active and on-screen tabs stay, and the call resolves with `[]`.
- **Hide other tabs** hides every tab but the ones on screen, which `chrome.tabs.hide` refuses.
- **Show** / **Show all** bring them back. Switching to a hidden tab (the command bar finds it) shows it too, and so does turning the extension off.

The list shows the tabs of every normal window (on Linux each tab has a window of its own), follows `tabs.onUpdated` with `changeInfo.hidden`, and the counts come from `tabs.query({ hidden })`.
