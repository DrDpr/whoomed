# Changelog

## 0.1.0 (2026-12-27)

First public version, for Windows 11. It replaces the 0.1.0 released on 26 December, so download it again if you got that one.

- **Memory:** free RAM, and a bar of what is using it, ordered by what comes back. Open apps sit beside the free space, then shared memory, then Windows.
- **Open apps:** the biggest first, with an icon for each open process. Helper processes count toward the app that started them. When you close an app, the page says how much RAM came back.
- **Apps that hold memory:** apps that start with Windows and reserve far more memory than they use, with where to look to turn them off.
- **Notices:** one when free RAM drops below a level you set, and others as data adds up on limited networks.
- **Data:** what each network used, and which apps were busy at the time.
- **Apps:** crashes, freezes and apps that keep opening command windows.
- **Tray icon:** your three biggest apps as pieces, or free RAM as a number. When RAM is low, the biggest piece turns red and that app's own icon drops in beside it. The window's taskbar button shows the same picture.
- **For agents:** a read-only MCP server, `whoomed.exe --mcp`.
