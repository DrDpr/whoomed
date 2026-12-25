# Whoomed

Shows which apps are using your PC's RAM and internet data, and tells you when RAM is running low.

It runs in the tray, and its icon shows your three biggest apps. When RAM is low, the biggest one's own icon appears in it. Open it for the full list, the data you've used today, and what crashed or froze.

This is an early version, for Windows 11. It's free and MIT licensed, so you and your coding agent can change it to fit.

![The Memory page, with 1.8 GB of RAM free and the biggest apps listed](documentation/images/memory.png)

## Get it

1. Download the `setup.exe` from the [latest release](https://github.com/DrDpr/whoomed/releases/latest) and open it. If Windows shows a warning, choose **More info**, then **Run anyway**.
2. Find Whoomed in the tray, or behind the ^ arrow.
3. To start it when you sign in, turn on **Start with Windows** at the bottom of the Memory page.

It installs without administrator rights, and you can remove it from Windows' **Installed apps**. New versions are on the [releases page](https://github.com/DrDpr/whoomed/releases).

## What you can do with it

| You want to know | Look at |
| :--- | :--- |
| Which apps are using the most RAM | Memory |
| How much hotspot data you've used, and which apps were busy | Data |
| What froze or crashed, or keeps opening command windows | Apps |
| How much RAM is free at a glance | The tray icon, set to show a number |

## How it behaves

- Sends a notice when free RAM drops below the level you set.
- Sends notices about data only on networks that you or Windows marked as limited.
- Lists crashes and freezes, and sends no notices about them.
- Never closes an app.

## What it saves

Readings stay on your PC, in `%LOCALAPPDATA%\com.drdpr.whoomed`. An agent can read them only if you connect one.

| Reading | Kept for |
| :--- | :--- |
| Free RAM and the biggest apps | 14 days |
| Data used on each network, by name, and which apps were busy and the addresses they were connected to | 31 days |
| Crashes, freezes and apps that kept opening command windows | 90 days |

## Use it with your agent

Claude or another agent can answer questions like "what used my data today?" It can read everything in the table above, and can't change anything.

```powershell
claude mcp add whoomed -- "$env:LOCALAPPDATA\Whoomed\whoomed.exe" --mcp
```

## Build it yourself

You need:

- [Git](https://git-scm.com/downloads/win)
- [Node](https://nodejs.org) 22.12 or newer
- [Rust](https://rustup.rs) 1.92 or newer
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with **Desktop development with C++** selected

**With perfect-install**

[perfect-install](https://github.com/DrDpr/perfect-install) takes a repo and gives you the installed app. One command, `pfi`, works out how the project is built, gets its packages, builds it and installs it. It handles Tauri apps like Whoomed, and Node, Python and Android ones.

Get it once:

```powershell
git clone https://github.com/DrDpr/perfect-install
cd perfect-install
npm link
```

Then install Whoomed:

```powershell
cd ..
git clone https://github.com/DrDpr/whoomed
cd whoomed
pfi
```

It shows you every command and asks before the first build. Later, `pfi install` brings you up to the latest version, and `pfi --here` installs your own changes.

**By hand**

| Command | What it does |
| :--- | :--- |
| `npm install` | Gets the packages, once |
| `npm run tauri build` | Builds the app and its installer |
| `npm run dev` | Opens the window in a browser, on made-up readings |
| `npm run check` | Runs the type checks, lint and tests |
| `npm run test:native` | Drives a separate test copy for three minutes, in a throwaway folder |

## The name

OOM is short for "out of memory", so Whoomed asks "Who OOM'd?": which app used up the RAM?

You paid for the whole PC. Use the whole PC.
