# December 2026 tweaks review

Reviewed December 24, 2026. Goal: more one-switch tweaks, without filler. 18
research areas were covered, including what paid tweak apps advertise. 51 ideas
were proposed and each was checked twice: once for evidence, once for the
technical details and safety. Research only read settings; nothing was changed
on the development PC.

## Added

| Control | What it changes | Evidence and limits |
| --- | --- | --- |
| Highest monitor refresh rate | Main monitor only, at its current resolution. See below. | [Microsoft](https://support.microsoft.com/en-us/windows/change-your-display-refresh-rate-in-windows-c8ea729e-0678-015c-c415-f806f04aae5a). No gain on monitors already at their top rate. |
| NVIDIA V-Sync off | Global profile: Vertical Sync (`0x00A879CF`) = Force off (`0x08416747`). Only while G-SYNC is off. | [NVIDIA's latency guide](https://www.nvidia.com/en-us/geforce/guides/system-latency-optimization-guide.md) recommends V-Sync off if tearing is acceptable. NVIDIA advises per-game rather than global use; the card says so. |
| NVIDIA game filters off | Global profile: Enable Ansel (`0x1075D972`) = 0. Only when Game Filters are on. | [Tom's Hardware](https://www.tomshardware.com/pc-components/gpus/we-tested-nvidia-app-performance-problems-games-run-up-to-15-percent-slower-with-the-app) measured the FPS cost in December 2024. Driver 616.64 checks this setting before loading the hook. |
| Discord and browser freeze fix | `Dwm\OverlayMinFPS` = 0. Windows 11 24H2 and newer. | [Microsoft documents the value](https://learn.microsoft.com/en-us/windows/win32/dwm/registry-values). User reports only; troubleshooting. |
| Wi-Fi scan spike fix | Intel `BgScanGlobalBlocking` = On Good RSSI, only when the driver lists it. | [Intel](https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html). Drivers from 22.150 on hide it; the hidden value is not forced. Replaces the earlier rejection, because this choice still scans on weak signal. |
| Killer and SmartByte off | Disables seven named vendor services. Never drivers. | [Riot](https://support.riotgames.com/en-us/riot/connectivity/disable-killer-network-service) and [Intel](https://www.intel.com/content/www/us/en/support/articles/000058995/ethernet-products/intel-killer-ethernet-products.html). |
| Keep game volume in calls | `UserDuckingPreference` = 3. | [Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-attenuation). Earlier reviews rejected it as unproven; the Sound control panel writes this value and the audio service reads it. |
| Bluetooth AAC off | `BthA2dp\Parameters\BluetoothAacEnable` = 0. Windows 11 with a paired headset. | [Microsoft's codec order](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio) puts AAC before aptX. The value itself is not documented; published driver traces show it works. |
| Bluetooth stereo lock | Disables `BTAGService`. Needs a paired headset and another microphone. | Microsoft lists the service as [OK to disable](https://learn.microsoft.com/en-us/windows/iot/iot-enterprise/optimize/services). |
| Keyboard language switch lock | `Keyboard Layout\Toggle`: three values = 3. Needs two layouts. | [SPI_SETLANGTOGGLE](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow). |
| Left Windows key off | `Scancode Map` for E0 5B. Hidden if a map exists. Aggressive. | [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-class-drivers). |
| Power and sleep button guard | Both button actions = Do nothing, plugged in. | [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/power-button-and-lid-settings-power-button-action). |
| Longer update-free hours | Active hours policy, 9 AM to 3 AM. Pro and higher. | [Microsoft](https://learn.microsoft.com/en-us/windows/deployment/update/waas-restart). |
| Keep my GPU driver | `ExcludeWUDriversInQualityUpdate` = 1. Pro and higher. | [Microsoft](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-update#excludewudriversinqualityupdate). Security and quality updates continue. |
| Post-crash slowdown block | `FTH\Enabled` = 0. | [Microsoft](https://learn.microsoft.com/en-us/windows/win32/win7appqual/fault-tolerant-heap). Prevents future slowdowns only. |
| Chrome tab memory saver | Two Chrome policies. Chrome 126 or newer. | [Google](https://support.google.com/chrome/answer/12929150?hl=en). |

Two existing tweaks grew instead of getting a second card: USB disconnect fix
also sets USB 3 link power management (`d4e98f31-…`) to 0, and Ethernet
optimization also sets Intel's `EEELinkAdvertisement` to 0.

## How the refresh rate switch stays safe

The November checkup review left this out because a background switch would lose
the Windows keep-or-revert prompt, and display names change between reconnects.
Both are now handled:

- The new rate is only tried, not saved. A second, windowless copy of Rankly
  makes the switch and switches back unless it is told to keep it. That covers a
  black screen, a missing answer, and Rankly closing or crashing.
- Only **Keep** saves the rate. Escape, **Switch back**, and 15 seconds of
  silence all return to the old one. A restart does too.
- Backups name the exact monitor, not `DISPLAY1`. If it is unplugged, Recovery
  leaves its rate alone, says so, and continues.
- It is off for Remote Desktop, duplicated screens, and Windows 11 Dynamic
  refresh rate. It will not start while a fullscreen game has its own mode.
- Rankly warns when Windows reports lower color depth, softer color detail, or
  HDR turning off at the new rate.

## Real, but not ready

| Candidate | What is missing |
| --- | --- |
| Windows 11 Best performance mode | A Windows 11 laptop, to check how it interacts with Performance power. |
| Lenovo performance mode | A Legion or LOQ laptop. |
| AMD Anti-Lag | A Radeon PC. AMD's interface is now public and MIT licensed. |
| DLSS Performance mode | An in-game test. Some users report that global DLSS overrides are ignored. |
| Motherboard installer off | An apply, restart, and restore test. The value is undocumented. |
| OneDrive upload limit | Proof that personal accounts follow the policy. |

## Considered, not added

| Candidate | Reason |
| --- | --- |
| Xbox button for Game Bar, touchpad while typing, Print Screen snipping, location scans | Plain Windows Settings switches. |
| Larger shader cache, bigger receive buffers, Ethernet idle restriction | Defaults already suit nearly everyone. |
| Fixed page file, block all startup apps, notifications on Home, wake timers | Side effects or too little benefit. |
| Nahimic service, laptop NVIDIA default, faster DLSS frame generation | Could not be shown to work with one switch. |
| Virtual machine platform off | Weakens security beyond the Memory Integrity tweak. |
| Widgets off | Windows blocks apps from writing it. |
| Radeon power boost | Overclocking. |
| NVIDIA App service, Meta VR service, Corsair polling, AMD hotkeys, Wi-Fi priority, Arc shaders, compatibility scan | Weak evidence, breaks the app it belongs to, or does not hold. |

## Validation

Tests cover exact values, support checks, and apply and restore for every new
switch. Registry changes, including the binary key map, also ran through real
PowerShell in a disposable registry key. The read-only scan of the development
PC (Windows 10, RTX 4070) reported 10 of the 16 as available and gave a correct
reason for the rest. It read the 240 Hz monitor correctly, already at its highest
rate.

No new switch was applied to a real PC. Before release, try these on hardware:
the refresh rate switch from 60 Hz (keep, switch back, no answer, and ending
Rankly in Task Manager during the 15 seconds), NVIDIA V-Sync off in one DX11 and
one DX12 game, both Bluetooth switches with a real headset, Killer and SmartByte
off on an affected PC, the freeze fix on Windows 11 24H2, and Keep game volume in
calls after a sign-out and a restart.
