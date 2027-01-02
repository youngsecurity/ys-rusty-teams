---
status: proposed
date: 2026-12-10
---

# ADR 0036: The Linux tray icon is a symbolic glyph

## Context

The tray item sent the colored app icon as a pixmap. In a KDE or GNOME panel every other icon is a one-color glyph in the panel's text color, so ours was the one that ignored the panel theme. A pixmap cannot be recolored by the host.

Options were: keep the colored pixmap, render a white or dark pixmap after guessing the panel color, or name a symbolic icon and let the host color it. A named icon has to be where the host can find it: a folder announced with `IconThemePath` (Plasma 6.8 did not load the glyph from there), or the user's `hicolor` theme.

## Decision

With the default app icon, the tray item names a one-color glyph of the logo, plain or with the unread dot. On start the app writes both glyphs into the user's `hicolor` (`symbolic/apps`), also when it runs from a package, and refreshes the icon caches when a file changed. Uninstall removes them.

The colored pixmap is still sent. It is what the host shows in a Flatpak (the host cannot read the sandbox's data folder), and when the glyphs cannot be written.

## Consequences

- The icon follows the panel on Plasma with an icon theme that follows the color scheme, and on GTK hosts.
- An icon theme that does not recolor shows the glyph's own light color. On a light panel that is hard to see. (A second app icon in Settings used to bring the colored one back; that choice was removed with #533.)
- A package install leaves two small files in the user's home after removal.
- No setting for a colored default icon in the tray.
