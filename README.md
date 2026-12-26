# Whoomed

![Whoomed shows which apps are using your PC's RAM. You can close one and see what comes back, get told before RAM runs out, and find what used up your hotspot.](documentation/images/top.png)

Shows which apps are using your PC's RAM, and how much comes back when you close one.

It runs in the Windows tray, the row of small icons beside the clock, and sends a notice when free RAM gets low. It also counts the internet data your PC uses, and keeps a list of what crashed or froze.

This is an early version. It's free and [MIT licensed](LICENSE), so you and your coding agent can change it to fit.

## What you need

- Windows 11. It hasn't been tried on Windows 10.

You don't need administrator rights.

## Set up Whoomed

1. Download the `setup.exe` from the [latest release](https://github.com/DrDpr/whoomed/releases/latest).
2. Open it. If Windows shows a warning, choose **More info**, then **Run anyway**.
3. Open Whoomed from the Start menu.

To check that it worked, look for its icon in the tray. It may be behind the **^** arrow.

To have it start when you sign in, turn on **Start with Windows** at the bottom of the Memory page.

## Get some RAM back

1. Click the tray icon. A small panel shows your free RAM and your three biggest apps.

   ![The tray panel, with 3.5 GB of RAM free and Chrome, Steam and Claude as the biggest apps](documentation/images/tray.png)

2. Choose **Open Whoomed**.
3. Find the biggest app under **Open apps**. Its size includes the helper processes it started.
4. Save your work in that app, then close it the way you usually do. Whoomed never closes an app for you.

The Memory page then says how much came back, such as "Chrome closed, and 1.1 GB came back." If the app is still in the list, it's still running, often in the tray.

## What the Memory page shows

The bar shows all the RAM in use. The parts nearest the free space are the ones you can get back.

| Part | What it is | When it comes back |
| :--- | :--- | :--- |
| Open apps | The apps you're running, with their helper processes | When you close them |
| Shared and graphics | Memory that apps share, and memory used for graphics | Some of it, as apps close |
| Windows and background | Windows, drivers and services | Some of it, when you restart |

Some apps start with Windows and reserve far more memory than they use. Reserved memory is set aside for an app, whether or not it uses it. When it fills up, new apps may fail to open, even with RAM free. Whoomed lists these apps after 12 hours of readings, and shows where to look to stop them from starting.

## What it tells you

| You want to know | Look at |
| :--- | :--- |
| Which apps are using your RAM | Memory |
| How much data you've used on each network, and which apps were busy | Data |
| What crashed or froze, or keeps opening command windows | Apps |
| Which apps are biggest right now | The tray icon, which shows your top three |
| How much RAM is free, without opening anything | The tray icon, with **Icon in the taskbar** set to **Number** |

Whoomed sends two kinds of notices:

- **Low RAM**, when free RAM drops below the level you set on the Memory page.
- **Data adding up**, only on networks that you or Windows marked as limited.

To pause both, right-click the tray icon and choose **Quiet for 1 hour**.

## What it saves

Readings stay on your PC, in `%LOCALAPPDATA%\com.drdpr.whoomed`. An agent can read them only if you connect one.

| Reading | Kept for |
| :--- | :--- |
| Free RAM and the biggest apps | 14 days |
| Data used on each network, by name, with the apps that were busy and the addresses they connected to | 31 days |
| Crashes, freezes and apps that kept opening command windows | 90 days |

## Use it with your agent

Claude or another agent can answer questions like "what used my data today?" It can read everything in the table above, and it can't change anything.

To connect Claude Code, run this in PowerShell:

```powershell
claude mcp add whoomed -- "$env:LOCALAPPDATA\Whoomed\whoomed.exe" --mcp
```

## When something goes wrong

**I closed an app and less came back than its size.** Another app may have taken some of it at the same time. If the change doesn't fit what the app was using, Whoomed only says that the app closed.

**Most of my RAM is under "The other … in use".** Open that line to see what it is. If the Windows part keeps growing, restarting your PC brings it back down.

**An app I don't recognize holds a lot of memory.** Look up what it does before you stop it from starting. Some of these apps run fans, lights or backups.

**The notices come too often.** Lower the level on the Memory page. It shows how often that level would have told you in the last few days.

**I want to remove it.** Open **Installed apps** in Windows Settings and uninstall Whoomed.

## Build it yourself

You need:

- [Git](https://git-scm.com/downloads/win)
- [Node](https://nodejs.org) 22.12 or newer
- [Rust](https://rustup.rs) 1.92 or newer
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with **Desktop development with C++** selected

**With perfect-install**

[perfect-install](https://github.com/DrDpr/perfect-install) installs an app from its repo, so you don't need to know the build steps. Once you've [set it up](https://github.com/DrDpr/perfect-install#set-up-pfi), run:

```powershell
pfi install DrDpr/whoomed
```

It downloads the repo to the `Apps` folder in your user folder, shows you every command, and waits for your OK. It asks again only if the commands change.

To update later, run `pfi install whoomed` from any folder. To install your own changes, run `pfi --here` in the repo's folder.

**By hand**

Download the repo and go to its folder:

```powershell
git clone https://github.com/DrDpr/whoomed
cd whoomed
```

| You want to | Run |
| :--- | :--- |
| Get the packages, once | `npm install` |
| Build the app and its installer | `npm run tauri build` |
| See the window in a browser, with made-up readings | `npm run dev` |
| Run the type checks, lint and tests | `npm run check` |
| Test the built app for about three minutes, as a separate copy | `npm run test:native` |

## Whoomed

OOM is short for "out of memory", so Whoomed asks "Who OOM'd?": which app used up the RAM?

The [changelog](CHANGELOG.md) lists what's in each version.
