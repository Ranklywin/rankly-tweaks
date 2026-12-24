# Performance and input-delay review

Reviewed November 15, 2026. Rule for this pass: add only tweaks with a
documented mechanism and a real effect on performance or input delay. Nothing
is better than a weak tweak. No checkers or utilities.

## Added

| Control | What it changes | Evidence |
| --- | --- | --- |
| NVIDIA highest refresh rate | Global driver profile: Preferred refresh rate (`0x0064B541`) = 1, Highest available. Restore deletes it (application-controlled). | ID and values from [NvApiDriverSettings.h](https://github.com/NVIDIA/nvapi/blob/main/NvApiDriverSettings.h). NVIDIA's [control panel help](https://www.nvidia.com/content/Control-Panel-Help/vLatest/en-us/mergedProjects/nv3d/Manage_3D_Settings_(reference).htm): overrides the application's refresh rate with the highest available; disabled while variable refresh is on. [Blur Busters](https://blurbusters.com/gsync/gsync101-input-lag-tests-and-settings/) notes it only affects exclusive fullscreen and that the NVIDIA app no longer shows it. |
| Performance power: P-cores | On hybrid CPUs only, also sets the Efficiency Class 1 energy preference (`36687f9e-…6864`) to 0 and maximum state (`bc5038f7-…35ed`) to 100, plugged in. | Microsoft: the ["1" suffix marks efficiency class 1 cores](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configure-processor-power-management-options), and [0 favors performance](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-perfenergypreference). `powercfg /qh` on the development PC: Balanced keeps both energy preferences at 33; High performance sets both to 0. Before this, the tweak changed only the class 0 (E-core) value. |

The refresh-rate control is offered only where it can help: an NVIDIA driver,
the main display on the NVIDIA GPU, G-SYNC not turned on, and a refresh rate
above 60 Hz listed at the current resolution. A read-only scan of the
development PC (RTX 4070, 240 Hz, no G-SYNC) reported it available and unset,
and the driver returned the setting's name for the ID.

## Considered, not added

| Candidate | Reason |
| --- | --- |
| Low Latency Mode "Ultra" | Cannot be done through the driver's public interface; see below. |
| Vulkan/OpenGL present method (DXGI swapchain) | Documented ID, but reports are mixed: it fixes latency in some apps and halves frame rate or breaks rendering in others. Not safe as a global switch. |
| Core parking for P-cores (`CPMINCORES1`) | High performance leaves it at 0, so there is no Microsoft baseline to copy, and no hybrid hardware to test on. |
| AMD Anti-Lag, Intel Arc low latency | Need vendor SDKs and hardware that was not available to verify. |
| Texture filtering quality, shader cache size, threaded optimization | Negligible or default-optimal on current GPUs. |
| Windows 11 Low Latency Profile | Targets app launches and menus; reported gaming differences are within benchmark noise. |
| Timer, HPET, MMCSS, TCP, forced MSI, priority and memory packs | Earlier exclusions stand. No new evidence. |

### Why Ultra is not offered

Checked on the development PC (driver 616.64, NVIDIA Control Panel 8.1.969) by
choosing Ultra in the control panel and reading the result.

- The control panel stored three values in the Base Profile: `0x0005F543` = 2,
  `0x007BA09E` (Maximum pre-rendered frames) = 1, and `0x10835000` = 1. They
  were read from the driver's settings database file, and they match NVIDIA
  Profile Inspector's community list.
- NVAPI lists and reads only `0x007BA09E`. It reports the other two as not
  found, returns no name or allowed values for them, and refuses to set either
  one with `NVAPI_SETTING_NOT_FOUND` (-160).

Rankly could not write Ultra, verify it, back it up, or show its state, so
adding it would only produce a tweak that fails to apply. Editing the driver's
database file directly is not an option. The part of Ultra that the public
interface accepts, Maximum pre-rendered frames = 1, is what **NVIDIA low
latency** already applies.

`ultra_settings_through_the_public_interface` in `tests/nvidia_probe.rs` repeats
the check in a session that is never saved; `dump_global_profile` lists what
the public interface can see.

## Validation

`cargo test`: 48 passed, 5 new (exact value, each support check, mode-list
parsing, engine apply/restore to the driver default, hybrid-only power
settings, old and new backups). The parity suite records the two added
power-setting reads; every recorded resolution case is unchanged. `npm test`:
20 passed. `npm run build` passed. The browser fixture showed the new card and
details without console errors.

Rankly wrote no setting to this PC; the only change was Low Latency Mode set to
Ultra by hand in the NVIDIA Control Panel for the check above. No hybrid CPU was
available, and no game benchmark was run.
