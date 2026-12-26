# Changelog

## 1.4.0

- 4 new tweaks, each with one switch and full undo: Ryzen X3D power plan, Prefer
  5 GHz Wi-Fi, Intel usage reporting off, and Monitor and TV sound fix.
- Gaming power plan is no longer offered on 12- and 16-core Ryzen X3D processors,
  which need the Balanced plan to keep games on their faster cores.
- Wi-Fi U-APSD compatibility now recognizes the setting in Intel's drivers.

## 1.3.0

- NVIDIA highest refresh rate: fullscreen games that ask for 60 Hz use your
  monitor's highest rate instead. For displays without G-SYNC turned on.
- Performance power now also tunes the P-cores on CPUs with performance and
  efficiency cores. Apply it again to pick up the change.
- 16 new tweaks, each with one switch and full undo:
  - Graphics: Highest monitor refresh rate, NVIDIA V-Sync off, NVIDIA game
    filters off, and a Discord and browser freeze fix for Windows 11 24H2.
  - Network: Wi-Fi scan spike fix for Intel, and Killer and SmartByte off.
  - Sound: Keep game volume in calls, Bluetooth AAC off, Bluetooth stereo lock.
  - Fewer interruptions: Keyboard language switch lock, Left Windows key off,
    Power and sleep button guard, Longer update-free hours.
  - Windows: Keep my GPU driver, Post-crash slowdown block, Chrome tab memory
    saver.
- USB disconnect fix now also covers USB 3 link power saving. Ethernet
  optimization now covers older Intel drivers. Apply them again to pick up the
  change.
- Highest monitor refresh rate asks before keeping the new rate, and switches
  back by itself after 15 seconds. The performance checkup links to it.
- Recovery no longer gets stuck when a backed-up service was uninstalled or a
  monitor was unplugged.

## 1.2.1

- Play ranked Fortnite on Rankly: a sidebar card, an Overview button, and a
  small invite you can close. Links open rankly.win only when clicked.
- The Overview banner follows light mode and shows the current Emerald emblem.

## 1.2.0

- NVIDIA tweaks: low latency, maximum performance, and a G-SYNC low-latency
  setup with a frame cap matched to your refresh rate.
- Multi-plane overlay off, for flicker or stutter in borderless games.
- Prefer performance cores on CPUs with P-cores and E-cores.
- Removed Variable refresh for more games (it is in Windows Settings); old
  backups still restore.

## 1.1.0

- Rebuilt on Tauri 2 with a Rust backend: a much smaller download and memory
  footprint. Existing recovery backups restore unchanged.
- Ships as an installer with in-app updates, verified by signature before
  installing. Replaces the portable executable.
- Performance checkup on Overview: flags a monitor below its highest refresh
  rate, a monitor on integrated graphics, memory at base speed or in one
  channel, laptops on battery, and missing or old graphics drivers.
- Mouse polling test on the new Input page.
- Variable refresh for more games (Windows VRR option).
- Update check: a notice offers newer releases. Nothing installs until you
  choose Update now; checks can be turned off in Settings.

## 1.0.0

First release: Windows gaming controls, support checks, local recovery,
custom dropdowns, dark/light themes, and sidebar social links.
