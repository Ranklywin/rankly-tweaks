# Second December 2026 tweaks review

Reviewed December 26, 2026. Goal: reach 60 tweaks, with no placebo. 16 areas were
searched, and every surviving idea was checked for evidence and for technical
safety. Finders dropped 265 ideas themselves. 19 went to checking, and 4 passed.
The library is now 53 tweaks. The other 7 were not filled with weak ones.

Research only read settings; nothing was changed on the development PC.

## Added

| Control | What it changes | Evidence and limits |
| --- | --- | --- |
| Ryzen X3D power plan | Switches to Balanced (`381b4222-…`). Only the 7900X3D, 7950X3D, 9900X3D, 9950X3D, 7945HX3D, and 9955HX3D, with AMD's `amd3dvcache` driver present and a plan that is not already a Balanced type. | [Gamers Nexus](https://gamersnexus.net/cpus/amd-ryzen-9-9950x-cpu-review-benchmarks-vs-7950x-9700x-14900k-more): "Balanced is required" for core parking, and missing parking can cost double-digit percentages. No direct Balanced against High performance test was found. |
| Prefer 5 GHz Wi-Fi | Intel `RoamingPreferredBandType` = the driver's "Prefer 5GHz band". Only from "No Preference". | [Intel](https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html). Replaces the September rejection ("depends on coverage"): Rankly now checks that the PC is on 2.4 GHz and the same network is at -70 dBm or better on 5 GHz. |
| Intel usage reporting off | Disables the four Intel Computing Improvement Program services. | [Intel](https://www.intel.com/content/www/us/en/support/articles/000038259/software/software-applications.html) describes it as optional. High CPU use is reported by users, not measured. |
| Monitor and TV sound fix | `PerformanceIdleTime` = 0 for active HD Audio devices. | [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-device-class-inactivity-timer-implementation) documents the timer and 0 as off. NVIDIA's driver sets 4 seconds on the development PC. A sound fix, not a performance gain. |

## Fixed in existing tweaks

- **Gaming power plan** was offered on the X3D processors above, where High
  performance can stop core parking. It is now unavailable there. Backups still
  restore.
- **Wi-Fi U-APSD compatibility** looked for `uAPSD`. All five Intel drivers included
  with Windows that have this setting call it `uAPSDSupport`, so the switch was
  probably never available. Both names now work.

## Real, but needs hardware

| Candidate | What is missing |
| --- | --- |
| Lighter DLSS model for RTX 20/30 (`0x10E41DF3` = 11) | Proof that the global value changes the model a game loads. An RTX 4070 can show this. NVIDIA lists 5.05 ms for model M against 2.39 ms for K on an RTX 3060 at 1440p. |
| G-SYNC in borderless games (`0x1194F158` and `0x1094F1F7` = 2) | Proof that the two values alone switch the mode. Needs G-SYNC turned on. |
| Prefer the V-Cache cores (`amd3dvcache\Preferences\DefaultType` = 1) | A 12- or 16-core X3D PC. |
| Wi-Fi priority for game packets (DSCP 46) | A packet capture from a second device, on Windows Home and Pro. |
| Dell SupportAssist and Data Vault off | A Dell PC. It also stops update reminders. |

## Considered, not added

| Candidate | Reason |
| --- | --- |
| OBS as administrator | Works, but lets any program that can add an OBS plugin gain administrator rights. |
| OneDrive automatic upload limit | Microsoft says the last setting stays after the policy is removed, so undo is not exact. |
| Browser memory limit | No vendor value, and heavy users would sit in constant memory pressure. |
| Widgets policy | No measured gain, and Windows' UCPD protection driver names this value. |
| Razer Chroma services | The one report of a gain came from uninstalling. Disabling stopped a game from starting. |
| Logitech lighting service, sound effects off, screen edge swipes, Intel graphics power plan | No measured benefit or no documented gaming problem. |
| Resident Wi-Fi scan blocker | Needs an app running all the time, and results depend on the driver. |
| Shader cache cleanup guard | Windows' cleanup task ran here and the cache survived. |
| Edge sleeping tabs | Edge 152 and newer already sleep tabs after 15 minutes. |
| Processor security mitigations, Defender scan limits, GPU timeout, Ethernet offloads | Security cost, no gaming effect, or advice against it from Microsoft. |

## Validation

Tests cover exact values, support checks, and apply and restore for all four, plus
the two fixes. The sound timer also ran through real PowerShell in a disposable
registry key. A read-only scan of the development PC reported the sound fix as
available, and gave a correct reason for the other three.

No new switch was applied to a real PC before the v1.4.0 release. Still worth trying
on hardware: the X3D plan on a 12- or 16-core X3D PC, 5 GHz on an Intel Wi-Fi PC (the
band check has only run against test data), usage reporting on a PC that has it, and
the sound fix through a monitor on an NVIDIA GPU.

The 9900X and 9950X also use core parking according to Gamers Nexus. They are not
covered yet, because only X3D models were researched in depth.
