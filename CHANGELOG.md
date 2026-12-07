# Changelog

## 2.0.1

**[Download the installer](https://github.com/zahedshareef/Glide/releases/download/2.0.1/Glide-Setup.exe)**
or the **[portable .exe](https://github.com/zahedshareef/Glide/releases/download/2.0.1/Glide-Portable.exe)**.
Windows 10 1803 or later, x64.

### Fixed

- **Start when I sign in now works after upgrading from Glide 1.x.** Glide 2.0.0 carried the setting
  over but left Windows starting the old version. Glide now checks at startup that sign-in starts this
  copy and corrects it if not. If you already installed 2.0.0, just install 2.0.1 and start it once.

## 2.0.0

Glide 2 is a rewrite from the ground up. It's smaller, faster and much easier to tune, and it now lives
in your tray, one click away.

**[Download the installer](https://github.com/zahedshareef/Glide/releases/download/2.0.0/Glide-Setup.exe)**
(1.5 MB) or the **[portable .exe](https://github.com/zahedshareef/Glide/releases/download/2.0.0/Glide-Portable.exe)**.
Windows 10 1803 or later, x64. Installs for your account only, with no admin rights needed. Glide never
connects to the internet. Try it in your browser first at [glide.zaheds.com](https://glide.zaheds.com).

### What's new

- **Quick controls in the tray.** Click the tray icon for a flyout. From there you can switch Glide on or
  off, pick a preset, pause it for an hour, or turn it off for the app you just scrolled in. It also
  shows a graph of your last glide.
- **Five presets:** Crisp, Balanced (the default), Silk, Precise and Express. Pick one and fine-tune from
  there.
- **Settings in plain words.** Distance per notch, glide time, motion (Inertia or Fluid) and fast-spin
  boost replace step size in pixels, tail/head ratio and acceleration delta. A live curve shows exactly
  what each change does, and a test area lets you feel it.
- **Feels like your wheel, only smoother.** The page moves on the very first frame, so there's no added
  delay. Each glide ends crisply instead of creeping to a stop. Flick the wheel the other way and the
  page turns at once.
- **Per-app rules, simpler.** Switch Glide off for games, or give an app its own feel. Pick from the apps
  you have open, or use **Only apps I list** to smooth only the apps you choose.
- **Synced to your display.** Frames lock to your monitor's refresh rate, from 60 Hz to 360 Hz and above.
  When you aren't scrolling, Glide uses no CPU.
- **Stays out of the way.** Precision touchpads, Ctrl + wheel zoom, apps running as administrator and
  scrolling sent by other software all pass through untouched. Hold Alt (or a key you choose) to scroll
  without smoothing.
- **Live monitor.** See every frame Glide sends, the timing jitter, the app under your cursor and where
  each wheel event went.
- **Light and dark.** Glide follows Windows, or you can choose one.
- **Your settings, portable.** Export them to a file, import them on another PC, or reset to defaults.

### Upgrading from Glide 1.x

1. Quit Glide 1.x from its tray icon, then delete its folder. Two copies running at once will fight
   over the wheel.
2. Install Glide 2. Your settings and per-app profiles carry over automatically. The old file is kept
   next to them as `settings.v1.json`.
3. If you had **Start with Windows** on, open Glide's **General** page, then switch
   **Start when I sign in** off and on again. Until you do, Windows may still try to start the old
   version when you sign in. Fixed in 2.0.1, which does this for you.

### Good to know

- **Windows may say "Windows protected your PC"** the first time you run the installer, because it
  isn't code-signed yet. Click **More info**, then **Run anyway**.
- Settings live in `%APPDATA%\Glide\settings.json`, in the same place as before.
