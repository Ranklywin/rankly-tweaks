import { leanServices } from './aggressive.mjs';
import { networkSuiteServices, bluetoothCallServices, intelUsageServices } from './optional-services.mjs';
import { MEMORY_INTEGRITY_PATH } from './security-settings.mjs';
import { legacyTweaks } from './legacy-tweaks.mjs';
import { legacyV11Tweaks } from './legacy-v1.1-tweaks.mjs';
import { powerControls, networkControls } from './power-settings.mjs';
import { keyboardShortcuts } from './keyboard-settings.mjs';
import { wifiControls } from './wifi-settings.mjs';
const WINDOWS_UPDATE='HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\WindowsUpdate';
const reg=(path,name,value,kind='DWord',transform)=>({path,name,value,kind,...(transform?{transform}:{})});
const operations = (...ids) => ids.flatMap(id => legacyTweaks.find(t => t.id===id).operations || []);
// NVIDIA global driver profile settings (IDs and values from NVIDIA's NvApiDriverSettings.h).
// 'refresh-cap' resolves to a frame cap just under the main display's refresh rate.
const nvidia=(setting,value)=>({setting,value});
const NV_PRERENDER_LIMIT=0x007BA09E, NV_POWER_MODE=0x1057EB71, NV_VSYNC=0x00A879CF, NV_FRAME_LIMITER=0x10835002;
const NV_VSYNC_FORCE_ON=0x47814940, NV_VSYNC_FORCE_OFF=0x08416747;
// Ansel/Freestyle camera hook: 1 = allowed (default), 0 = never loaded into games.
const NV_GAME_FILTERS=0x1075D972;
// Preferred refresh rate: 0 = application-controlled (default), 1 = highest available.
const NV_REFRESH_OVERRIDE=0x0064B541;

/** @typedef {{path:string,name:string,value:number|string|number[],kind:string,transform?:string}} RegistrySetting */
/** @typedef {{id:string,name:string,category:string,icon:string,tag:string,impact:string,description:string,detail:string,tradeoff:string,restart:string,primary:boolean,aggressive?:boolean,source?:string,services?:string[],keyboardShortcuts?:readonly string[],wifiSetting?:{keyword:string,target:string,otherKeywords?:readonly string[],otherLabels?:readonly string[],from?:readonly string[]},admin?:boolean,minBuild?:number,proOnly?:boolean,hardware?:string,operations?:RegistrySetting[],power?:string,requireAllPowerSettings?:boolean,powerSettings?:{subgroup:string,setting:string,value:number,hybrid?:boolean}[],networkSettings?:{keyword:string,value:string[],required?:boolean}[],nvidiaSettings?:{setting:number,value:number|string}[],refreshRate?:boolean,audioIdle?:boolean}} Tweak */
/** @type {Tweak[]} */
export const tweaks = [
  {
    id:'gaming-optimization', name:'Gaming optimization', category:'Gaming', icon:'Gamepad2', tag:'Recommended', impact:'Gaming',
    description:'Prioritize your game and turn off Windows game recording.',
    detail:'Enables Game Mode and disables Windows game capture in one step.',
    tradeoff:'Turns off Game Bar recording and clips. OBS is unaffected.',
    restart:'Restart game', primary:true, operations:operations('game-mode','game-capture'),
  },
  {
    id:'app-notifications',name:'Quiet app notifications',category:'Gaming',icon:'BellOff',tag:'Optional',impact:'Fewer interruptions',
    description:'Silence app notification pop-ups across your Windows account.',
    detail:'Prevents applications from raising Windows toast notifications, including while a game is windowed. Applies across games and hardware. Windows system alerts, taskbar balloons, and in-game overlays are unaffected.',
    tradeoff:'Chat, mail, and other app alerts stay suppressed outside games too, until restored in Recovery. This is not an FPS boost. Requires Windows Pro, Enterprise, or Education; for scheduled quiet time or Home edition, use the Notification settings tool.',
    restart:'Instant',primary:true,admin:true,minBuild:19044,proOnly:true,
    operations:[reg('HKCU:\\SOFTWARE\\Policies\\Microsoft\\Windows\\CurrentVersion\\PushNotifications','NoToastApplicationNotification',1)],
    source:'https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-wpn#notoastnotification',
  },
  {
    id:'voice-ducking-off',name:'Keep game volume in calls',category:'Gaming',icon:'SlidersHorizontal',tag:'Voice chat',impact:'Game audio',
    description:'Stop Windows from turning your game down when a voice call starts.',
    detail:'By default Windows lowers other sounds by 80% while an app has a call open. This selects Do nothing, the same as the Communications tab in the classic Sound settings.',
    tradeoff:'Calls no longer stand out over the game, so balance the volumes yourself. Volume controls inside chat apps, such as Discord attenuation, are separate. Not an FPS boost.',
    restart:'Sign out',primary:true,
    operations:[reg('HKCU:\\Software\\Microsoft\\Multimedia\\Audio','UserDuckingPreference',3)],
    source:'https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-attenuation',
  },
  {
    id:'high-performance', name:'Gaming power plan', category:'CPU & power', icon:'Zap', tag:'Plugged-in PCs', impact:'Power',
    description:'Switch Windows to its High performance power plan.',
    detail:'Switches to the High performance plan, including its battery settings.',
    tradeoff:'May increase heat, fan noise, and battery use.',
    restart:'Instant', primary:true, hardware:'non-dual-x3d', power:'8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c',
  },
  {
    id:'x3d-balanced',name:'Ryzen X3D power plan',category:'CPU & power',icon:'Cpu',tag:'Ryzen 9 X3D',impact:'FPS',
    description:'Use the power plan AMD needs to keep games on the cores with extra cache.',
    detail:'Switches Windows to the Balanced plan. On 12- and 16-core X3D processors, only half of the cores have the extra cache. AMD\'s driver parks the other half while you play, and that needs Balanced. Gamers Nexus warns that games can lose 10% or more when parking does not work.',
    tradeoff:'Only for the 7900X3D, 7950X3D, 9900X3D, 9950X3D, 7945HX3D, and 9955HX3D. No change if you already use Balanced. Also needs Game Mode, an up-to-date Xbox Game Bar, and the AMD chipset driver.',
    restart:'Restart game',primary:true,hardware:'dual-x3d',power:'381b4222-f694-41f0-9685-ff5bb260df2e',
    source:'https://gamersnexus.net/cpus/amd-ryzen-9-9950x-cpu-review-benchmarks-vs-7950x-9700x-14900k-more',
  },
  {
    id:'mouse-acceleration', name:'Raw mouse feel', category:'Input', icon:'MousePointer2', tag:'Optional', impact:'Input',
    description:'Remove Windows pointer acceleration for consistent movement.',
    detail:'Keeps pointer movement linear instead of changing with your hand speed.',
    tradeoff:'Changes desktop mouse feel. Games using raw input are unaffected.',
    restart:'Sign out', primary:true,
    operations:operations('mouse-acceleration'),
  },
  {
    id:'keyboard-shortcuts',name:'Keyboard shortcut protection',category:'Input',icon:'SlidersHorizontal',tag:'Optional',impact:'Fewer interruptions',
    description:'Prevent accidental Sticky Keys, Filter Keys, and Toggle Keys shortcuts.',
    detail:'Turns off the accessibility shortcuts triggered by repeated Shift presses or holding right Shift or Num Lock. Can prevent accidental prompts or feature activation during play. Available only while all three accessibility features are off.',
    tradeoff:'These shortcuts stay off for your Windows account until restored in Recovery. Accessibility features remain available in Windows Settings. Preserves typing delays, repeat rates, and other options; does not improve FPS or input latency.',
    restart:'Instant',primary:true,minBuild:10240,keyboardShortcuts,
    source:'https://learn.microsoft.com/en-us/windows/win32/dxtecharts/disabling-shortcut-keys-in-games',
  },
  {
    id:'layout-switch-off',name:'Keyboard language switch lock',category:'Input',icon:'LockKeyhole',tag:'2+ layouts',impact:'Fewer interruptions',
    description:'Stop Alt+Shift and Ctrl+Shift from changing your keyboard language mid-game.',
    detail:'Turns off the Windows shortcuts that switch between installed languages and layouts. Offered only when two or more keyboard layouts are installed.',
    tradeoff:'Switch languages with Win+Space or the taskbar instead. Leave this off if you use Alt+Shift every day. Does not stop a game that changes the layout itself. Not an FPS boost.',
    restart:'Sign out',primary:true,hardware:'keyboard-layouts',
    operations:['Hotkey','Language Hotkey','Layout Hotkey'].map(name=>reg('HKCU:\\Keyboard Layout\\Toggle',name,'3','String')),
    source:'https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow',
  },
  {
    id:'windows-key-off',name:'Left Windows key off',category:'Input',icon:'LockKeyhole',tag:'Aggressive',impact:'Fewer interruptions',
    description:'Stop a missed key press from opening Start and pulling you out of a game.',
    detail:'Turns off the left Windows key with the Scancode Map built into Windows. No background app is needed. Unavailable if you already remap keys this way.',
    tradeoff:'The key stays off everywhere, for all users and keyboards, until restored. Shortcuts such as Win+L, Win+D, and Win+Shift+S then need a right Windows key, which many laptops lack. The Copilot key can stop working too. If your keyboard has its own Windows lock, use that instead.',
    restart:'Restart PC',primary:true,admin:true,aggressive:true,hardware:'windows-key',
    // Version and flags (8 bytes), two entries, E0 5B (left Windows) mapped to nothing, terminator.
    operations:[reg('HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Keyboard Layout','Scancode Map',[0,0,0,0,0,0,0,0,2,0,0,0,0,0,0x5B,0xE0,0,0,0,0],'Binary')],
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-class-drivers',
  },
  {
    id:'performance-power',name:'Performance power',category:'CPU & power',icon:'Cpu',tag:'Plugged-in PCs',impact:'CPU & device power',
    description:'Favor CPU boost and responsive device power while plugged in.',detail:'Tunes CPU performance and PCIe power saving together in your selected power plan. On CPUs with performance and efficiency cores, both core types are tuned.',
    tradeoff:'May increase heat, fan noise, and idle power use. Battery settings stay unchanged.',restart:'Instant',primary:true,admin:true,powerSettings:powerControls['performance-power'],
  },
  {
    id:'core-parking',name:'Reduce core parking',category:'CPU & power',icon:'Cpu',tag:'Advanced',impact:'CPU',
    description:'Keep more processor cores ready for work.',detail:'Reduces power-saving core parking while plugged in.',
    tradeoff:'Can increase power use. Unavailable on Ryzen X3D systems to preserve their core scheduling.',restart:'Instant',primary:true,admin:true,hardware:'non-x3d',powerSettings:powerControls['core-parking'],
  },
  {
    id:'active-cooling',name:'Active cooling preference',category:'CPU & power',icon:'Cpu',tag:'Hardware dependent',impact:'Thermal performance',
    description:'Favor fan cooling before reducing processor performance while plugged in.',
    detail:'Requests Windows active cooling in your current power plan. It may help maintain performance when a passive cooling policy was limiting the CPU and the firmware honors this setting.',
    tradeoff:'Can increase fan noise and power use. Many PCs already use active cooling or manage fans independently. Thermal protection remains enabled; battery settings stay unchanged.',
    restart:'Instant',primary:true,admin:true,requireAllPowerSettings:true,powerSettings:powerControls['active-cooling'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/device-level-thermal-management',
  },
  {
    id:'nvme-latency',name:'NVMe low-latency power',category:'CPU & power',icon:'HardDrive',tag:'NVMe drives',impact:'Storage response',
    description:'Reduce delays from NVMe idle power-state transitions while plugged in.',
    detail:'Sets primary and secondary NVMe transition latency tolerances to 0 ms, matching the AC values in Windows High performance. Applies to drives using Microsoft’s StorNVMe driver without switching your whole power plan.',
    tradeoff:'Can increase SSD power use and temperature. May help accesses after idle, not sustained throughput or guaranteed FPS. Already-matching settings need no change; battery values stay unchanged.',
    restart:'Instant',primary:true,admin:true,minBuild:18362,hardware:'nvme',requireAllPowerSettings:true,powerSettings:powerControls['nvme-latency'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/design/component-guidelines/power-management-for-storage-hardware-devices-nvme',
  },
  {
    id:'sata-link-power',name:'SATA link readiness',category:'CPU & power',icon:'HardDrive',tag:'SATA / AHCI',impact:'Storage response',
    description:'Keep supported SATA storage links active while plugged in.',
    detail:'Disables AHCI host- and device-initiated link power saving in your current power plan. Can avoid link wake-up delays on drives using Microsoft’s standard SATA AHCI driver.',
    tradeoff:'Increases storage power use. Helps only if link power transitions were causing delays; it does not increase a drive’s maximum speed. Battery settings stay unchanged.',
    restart:'Instant',primary:true,admin:true,hardware:'ahci',requireAllPowerSettings:true,powerSettings:powerControls['sata-link-power'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/disk-settings-link-power-management-mode---hipm-dipm',
  },
  {
    id:'gpu-scheduling',name:'GPU scheduling',category:'Graphics',icon:'Monitor',tag:'Hardware dependent',impact:'Graphics',
    description:'Let supported GPUs handle hardware scheduling.',detail:'Enables hardware-accelerated GPU scheduling when your driver supports it.',
    tradeoff:'Some games or capture setups work better with it off. Restart after changing.',restart:'Restart PC',primary:true,admin:true,minBuild:19041,hardware:'hags',
    operations:[reg('HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers','HwSchMode',2)],
  },
  {
    id:'windowed-gaming',name:'Windowed game optimization',category:'Graphics',icon:'PanelsTopLeft',tag:'Windows 11',impact:'Graphics',
    description:'Use modern presentation for windowed DX10 and DX11 games.',detail:'Enables Windows 11 optimizations for compatible windowed and borderless games.',
    tradeoff:'A game may need this turned off if presentation problems appear.',restart:'Restart game',primary:true,minBuild:22621,
    operations:[reg('HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences','DirectXUserGlobalSettings','SwapEffectUpgradeEnable=1;','String','semicolon')],
  },
  {
    id:'monitor-refresh-rate',name:'Highest monitor refresh rate',category:'Graphics',icon:'Monitor',tag:'Main display',impact:'Refresh rate',
    description:'Run your main monitor at its fastest rate. Many are left at 60 Hz.',
    detail:'Switches your main monitor to the highest refresh rate Windows lists at your current resolution. At 144 Hz a new frame can appear every 6.9 ms instead of every 16.7 ms at 60 Hz, so motion is smoother and input shows sooner. Rankly tries the rate for 15 seconds and switches back on its own unless you choose Keep. Resolution and other monitors stay the same.',
    tradeoff:'The screen can go black for a moment, so close games first. Uses a little more power. Some cables lower color quality or turn off HDR at the top rate; Rankly tells you if Windows reports that. If your monitor\'s advertised rate is not offered, use DisplayPort or the cable that came with it.',
    restart:'Instant',primary:true,refreshRate:true,
    source:'https://support.microsoft.com/en-us/windows/change-your-display-refresh-rate-in-windows-c8ea729e-0678-015c-c415-f806f04aae5a',
  },
  {
    id:'nvidia-low-latency',name:'NVIDIA low latency',category:'Graphics',icon:'MousePointer2',tag:'NVIDIA',impact:'Input delay',
    description:'Limit the driver to one queued frame so your inputs reach the screen sooner.',
    detail:'Sets Maximum pre-rendered frames to 1 in your NVIDIA global driver profile, the same as Low Latency Mode "On". When the GPU is the bottleneck, fewer frames wait in line, so each frame shows newer input.',
    tradeoff:'Helps GPU-limited DirectX 11, DirectX 9, and OpenGL games. DirectX 12 and Vulkan games manage their own queue, and games with NVIDIA Reflex override it. Can lower average FPS slightly when the CPU is the limit. Applies to every game until restored.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia',nvidiaSettings:[nvidia(NV_PRERENDER_LIMIT,1)],
    source:'https://github.com/NVIDIA/nvapi/blob/main/NvApiDriverSettings.h',
  },
  {
    id:'nvidia-max-performance',name:'NVIDIA maximum performance',category:'Graphics',icon:'Zap',tag:'NVIDIA',impact:'GPU clocks',
    description:'Stop the GPU from lowering its clocks during light scenes and menus.',
    detail:'Sets Power management mode to Prefer maximum performance in your NVIDIA global driver profile. The GPU keeps full clocks while a game runs instead of stepping down when the load drops, which can cause frame-time spikes when it ramps back up.',
    tradeoff:'Raises power use and heat whenever a 3D or GPU-accelerated app is open, including some browsers and launchers. Little effect in games that already keep the GPU fully busy. Applies until restored.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia',nvidiaSettings:[nvidia(NV_POWER_MODE,1)],
    source:'https://github.com/NVIDIA/nvapi/blob/main/NvApiDriverSettings.h',
  },
  {
    id:'nvidia-gsync-latency',name:'G-SYNC low-latency setup',category:'Graphics',icon:'Monitor',tag:'G-SYNC displays',impact:'Smoothness & latency',
    description:'Cap FPS just under your refresh rate with driver V-Sync on, the tested G-SYNC setup.',
    detail:'Turns on Vertical Sync and sets the NVIDIA Frame Rate Limiter just under your main display\'s refresh rate (224 FPS at 240 Hz, 138 at 144 Hz). With G-SYNC active, frames stay inside the variable refresh range: no tearing, and no V-Sync input delay from hitting the refresh limit.',
    tradeoff:'Requires G-SYNC or G-SYNC Compatible to be on for your main display. Caps every game, including ones you play uncapped, until restored. Turn off V-Sync inside games. After changing monitors or refresh rate, restore and apply again.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia-vrr',nvidiaSettings:[nvidia(NV_VSYNC,NV_VSYNC_FORCE_ON),nvidia(NV_FRAME_LIMITER,'refresh-cap')],
    source:'https://blurbusters.com/gsync/gsync101-input-lag-tests-and-settings/14/',
  },
  {
    id:'nvidia-refresh-rate',name:'NVIDIA highest refresh rate',category:'Graphics',icon:'Monitor',tag:'NVIDIA',impact:'Refresh rate',
    description:'Stop fullscreen games from running your monitor below its highest refresh rate.',
    detail:'Sets Preferred refresh rate to Highest available in your NVIDIA global driver profile. Some games start exclusive fullscreen at 60 Hz, or keep 60 Hz in their own settings, even on a 144 or 240 Hz monitor. The driver uses the highest rate your monitor supports at that resolution instead, so each frame reaches the screen sooner.',
    tradeoff:'Only changes games that ask for a lower rate in exclusive fullscreen; borderless and windowed games follow your desktop rate. A few old games tie their speed to 60 Hz V-Sync and can run too fast: cap those at 60 FPS or restore this. Applies to every game until restored.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia-fixed-refresh',nvidiaSettings:[nvidia(NV_REFRESH_OVERRIDE,1)],
    source:'https://www.nvidia.com/content/Control-Panel-Help/vLatest/en-us/mergedProjects/nv3d/Manage_3D_Settings_(reference).htm',
  },
  {
    id:'nvidia-vsync-off',name:'NVIDIA V-Sync off',category:'Graphics',icon:'Monitor',tag:'No G-SYNC',impact:'Input delay',
    description:'Cut V-Sync input delay in games that turn it on, in exchange for screen tearing.',
    detail:'Sets Vertical sync to Off in your NVIDIA global driver profile. V-Sync makes finished frames wait for the monitor, which adds the most delay on 60 Hz screens. Offered only while G-SYNC is off for your main display.',
    tradeoff:'Expect screen tearing, sometimes in windowed apps and video too; NVIDIA advises per-game settings for that reason. FPS is no longer held at your refresh rate, so the GPU can run hotter. Some games ignore it, so turn V-Sync off in the game as well. No gain if you already do. A few old games need V-Sync to run at the right speed.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia-no-vrr',nvidiaSettings:[nvidia(NV_VSYNC,NV_VSYNC_FORCE_OFF)],
    source:'https://www.nvidia.com/content/Control-Panel-Help/vLatest/en-us/mergedProjects/nv3d/Manage_3D_Settings_(reference).htm',
  },
  {
    id:'nvidia-filters-off',name:'NVIDIA game filters off',category:'Graphics',icon:'VideoOff',tag:'NVIDIA',impact:'FPS in some games',
    description:'Stop the driver from loading its game filter hook, which can cost FPS even when unused.',
    detail:'Turns off Ansel and Freestyle in your NVIDIA global driver profile. In December 2024 tests, having Game Filters enabled slowed some games by several percent with no filter active. Offered only when Game Filters are turned on in the NVIDIA app.',
    tradeoff:'Game Filters and Photo Mode stop working in every game, and RTX HDR and RTX Dynamic Vibrance may too. The NVIDIA app can still show Game Filters as on. The gain depends on the game.',
    restart:'Restart game',primary:true,admin:true,hardware:'nvidia-filters',nvidiaSettings:[nvidia(NV_GAME_FILTERS,0)],
    source:'https://www.tomshardware.com/pc-components/gpus/we-tested-nvidia-app-performance-problems-games-run-up-to-15-percent-slower-with-the-app',
  },
  {
    id:'mpo-off',name:'Multi-plane overlay off',category:'Graphics',icon:'PanelsTopLeft',tag:'Troubleshooting',impact:'Display stability',
    description:'Try this for flicker, black flashes, or stutter in borderless games or beside video.',
    detail:'Disables Windows Multi-Plane Overlay (MPO) with the registry value NVIDIA publishes for this. MPO lets the GPU compose some layers directly; on affected PCs it causes flicker, black flashes, or stutter in windowed and borderless games, often with a video or second monitor open.',
    tradeoff:'Only for existing flicker or stutter problems. MPO normally improves performance and power use, so turning it off can slightly raise GPU load where it was working well. Restart to apply or restore.',
    restart:'Restart PC',primary:true,admin:true,
    operations:[reg('HKLM:\\SOFTWARE\\Microsoft\\Windows\\Dwm','OverlayTestMode',5)],
    source:'https://nvidia.custhelp.com/app/answers/detail/a_id/5157',
  },
  {
    id:'overlay-freeze-fix',name:'Discord and browser freeze fix',category:'Graphics',icon:'PanelsTopLeft',tag:'Troubleshooting',impact:'App smoothness',
    description:'Try this if Discord or your browser freezes or stutters after you alt-tab from a game.',
    detail:'Lets Windows keep slow-updating app windows on a hardware overlay instead of moving them on and off it. This is the DWM setting Microsoft documents for overlay frame rates, and it keeps overlays on. Try it before Multi-plane overlay off.',
    tradeoff:'Only for this problem; many PCs will notice nothing, and it does not raise FPS. Has no effect while Multi-plane overlay off is applied. Restore it if you see flicker with G-SYNC or FreeSync. Microsoft may change this setting later.',
    restart:'Restart PC',primary:true,admin:true,minBuild:26100,
    operations:[reg('HKLM:\\SOFTWARE\\Microsoft\\Windows\\Dwm','OverlayMinFPS',0)],
    source:'https://learn.microsoft.com/en-us/windows/win32/dwm/registry-values',
  },
  {
    id:'hybrid-pcore',name:'Prefer performance cores',category:'CPU & power',icon:'Cpu',tag:'Hybrid CPUs',impact:'CPU scheduling',
    description:'Run long-running game threads on P-cores before E-cores while plugged in.',
    detail:'Sets the hidden Heterogeneous thread scheduling policy to Prefer performant processors in your current power plan, plugged in only. Long-running threads, such as a game\'s main and render threads, go to performance cores before efficiency cores.',
    tradeoff:'For CPUs with performance and efficiency cores. Windows 11 already places most games well, so gains are largest on Windows 10 and in games that stutter when they land on E-cores. Uses more power. Battery settings stay unchanged.',
    restart:'Instant',primary:true,admin:true,hardware:'hybrid-cpu',requireAllPowerSettings:true,powerSettings:powerControls['hybrid-pcore'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/configuration-for-hetero-power-scheduling-schedulingpolicy',
  },
  {
    id:'crash-slowdown-off',name:'Post-crash slowdown block',category:'CPU & power',icon:'MemoryStick',tag:'Troubleshooting',impact:'FPS after crashes',
    description:'Stop Windows from slowing a game down after it crashes several times.',
    detail:'When an app crashes repeatedly from memory errors, Windows adds a safety layer called Fault Tolerant Heap to it, which can make it much slower. This turns that feature off.',
    tradeoff:'Does nothing on a PC whose games do not crash, and does not clear a game Windows has already slowed down. A buggy old game may keep crashing instead of running slowly. Fix unstable RAM or overclocks first.',
    restart:'Restart PC',primary:true,admin:true,hardware:'crash-heap',
    operations:[reg('HKLM:\\SOFTWARE\\Microsoft\\FTH','Enabled',0)],
    source:'https://learn.microsoft.com/en-us/windows/win32/win7appqual/fault-tolerant-heap',
  },
  {
    id:'background-apps',name:'Background app control',category:'Windows',icon:'Layers',tag:'Optional',impact:'Background activity',
    description:'Stop supported Store apps from running in the background.',detail:'Restricts Windows app background activity across this PC. Desktop apps are unaffected.',
    tradeoff:'Some apps may stop syncing or sending notifications while closed.',restart:'Sign out',primary:true,admin:true,minBuild:15063,proOnly:true,
    operations:[reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy','LetAppsRunInBackground',2)],
  },
  {
    id:'update-bandwidth',name:'Update bandwidth control',category:'Network',icon:'Download',tag:'Optional',impact:'Bandwidth',
    description:'Limit background Windows downloads and stop update sharing.',detail:'Caps Delivery Optimization background downloads at 1 MB/s and turns off peer-to-peer update sharing.',
    tradeoff:'Background Windows and Store updates take longer. Updates remain enabled.',restart:'New downloads',primary:true,admin:true,minBuild:19041,proOnly:true,
    operations:[reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization','DOMaxBackgroundDownloadBandwidth',1024),reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization','DODownloadMode',0)],
  },
  {
    id:'update-hours',name:'Longer update-free hours',category:'Windows',icon:'Clock3',tag:'Optional',impact:'Fewer interruptions',
    description:'Keep automatic update restarts between 3 AM and 9 AM.',
    detail:'Sets Windows active hours to 9 AM until 3 AM, the longest span Windows allows. The usual default ends at 5 PM, so an idle or controller session in the evening can be closed by an update restart.',
    tradeoff:'Updates still install. Restart when Windows asks, especially if your PC is off overnight. Restarts can still happen after an update deadline. Replaces the active hours in Settings until restored, so early-morning players may prefer the default.',
    restart:'Instant',primary:true,admin:true,minBuild:19044,proOnly:true,hardware:'update-restarts',
    operations:[reg(WINDOWS_UPDATE,'SetActiveHours',1),reg(WINDOWS_UPDATE,'ActiveHoursStart',9),reg(WINDOWS_UPDATE,'ActiveHoursEnd',3)],
    source:'https://learn.microsoft.com/en-us/windows/deployment/update/waas-restart',
  },
  {
    id:'driver-updates-off',name:'Keep my GPU driver',category:'Windows',icon:'ShieldCheck',tag:'Optional',impact:'Driver stability',
    description:'Stop Windows Update from replacing the drivers you installed.',
    detail:'Excludes drivers from Windows Update. Microsoft confirms it can replace a newer graphics driver with an older one. Windows security and quality updates still install.',
    tradeoff:'Covers every driver, not only graphics. Get Wi-Fi, audio, and chipset drivers, including their security fixes, from the maker. Install your drivers before turning this on. Major Windows upgrades can still change drivers. Not an FPS boost.',
    restart:'Next update check',primary:true,admin:true,minBuild:19044,proOnly:true,
    operations:[reg(WINDOWS_UPDATE,'ExcludeWUDriversInQualityUpdate',1)],
    source:'https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-update#excludewudriversinqualityupdate',
  },
  {
    id:'ethernet-optimization',name:'Ethernet optimization',category:'Network',icon:'Network',tag:'Advanced',impact:'Network response',
    description:'Tune Ethernet packet handling and power saving together.',detail:'Uses supported low-latency, multicore processing, and energy-saving options on active Ethernet adapters, including older Intel drivers with their own energy-saving setting.',
    tradeoff:'Can increase CPU and power use. Results depend on your adapter; restart to activate.',restart:'Restart PC',primary:true,admin:true,networkSettings:networkControls['ethernet-optimization'],
  },
  {
    id:'ethernet-idle-sleep',name:'Ethernet idle-sleep fix',category:'Network',icon:'Network',tag:'Troubleshooting',impact:'Connection stability',
    description:'Try this for Ethernet dropouts or slow reconnection after idle.',
    detail:'Disables NDIS selective suspend only on active Ethernet adapters whose drivers expose and support that option. This is separate from Energy Efficient Ethernet and interrupt moderation.',
    tradeoff:'Uses more adapter power, including on battery. Keep the default unless idle-related problems occur. It is not an FPS or internet-ping boost. Restart to activate; Rankly does not interrupt the live connection.',
    restart:'Restart PC',primary:true,admin:true,networkSettings:networkControls['ethernet-idle-sleep'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/network/standardized-inf-keywords-for-ndis-selective-suspend',
  },
  {
    id:'wifi-performance',name:'Wi-Fi performance power',category:'Network',icon:'Network',tag:'Wi-Fi',impact:'Wireless power',
    description:'Favor Wi-Fi performance while plugged in.',detail:'Uses maximum wireless adapter performance in your plugged-in power settings.',
    tradeoff:'Uses more power. Driver support determines whether this setting takes effect.',restart:'Instant',primary:true,admin:true,hardware:'wifi',powerSettings:powerControls['wifi-performance'],
  },
  {
    id:'wifi-smps',name:'Wi-Fi antenna power fix',category:'Network',icon:'Network',tag:'Troubleshooting',impact:'Wi-Fi compatibility',
    description:'Try No SMPS for Intel Wi-Fi link problems with older access points.',
    detail:'Keeps the adapter’s receive antennas active. Intel documents No SMPS as a workaround for access points that handle antenna power saving poorly. Separate from the Windows Wi-Fi power-plan preference.',
    tradeoff:'For existing link-quality problems only. Uses more power on AC and battery; no guaranteed ping or FPS gain. Applies to supported connected Intel Wi-Fi adapters. Restart to activate or restore; Rankly leaves the live connection running.',
    restart:'Restart PC',primary:true,admin:true,minBuild:10240,wifiSetting:wifiControls['wifi-smps'],
    source:'https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html',
  },
  {
    id:'wifi-uapsd',name:'Wi-Fi U-APSD compatibility',category:'Network',icon:'Network',tag:'Troubleshooting',impact:'Wi-Fi compatibility',
    description:'Try disabling U-APSD when an access point causes poor receive speed.',
    detail:'Disables this Intel Wi-Fi power-saving option for access-point interoperability problems. It is already disabled by default on many drivers, so matching settings need no change.',
    tradeoff:'Can increase battery use, including during voice chat. Helps only affected connections; no guaranteed ping or FPS gain. Applies to supported connected Intel Wi-Fi adapters. Restart to activate or restore; Rankly leaves the live connection running.',
    restart:'Restart PC',primary:true,admin:true,minBuild:10240,wifiSetting:wifiControls['wifi-uapsd'],
    source:'https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html',
  },
  {
    id:'wifi-scan-spikes',name:'Wi-Fi scan spike fix',category:'Network',icon:'Router',tag:'Troubleshooting',impact:'Ping spikes',
    description:'Try this if Intel Wi-Fi spikes your ping every 5 or 10 minutes.',
    detail:'Sets Global BG Scan blocking to On Good RSSI, so the adapter skips its regular background scans while your signal is strong. It still scans when the signal is weak.',
    tradeoff:'Only for regular, timed ping spikes. Your PC can stay on a farther access point for longer, so avoid it if you move around or use mesh Wi-Fi. Many newer Intel drivers hide this option, and then it is unavailable here. Restart to activate or restore.',
    restart:'Restart PC',primary:true,admin:true,minBuild:10240,wifiSetting:wifiControls['wifi-scan-spikes'],
    source:'https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html',
  },
  {
    id:'wifi-5ghz',name:'Prefer 5 GHz Wi-Fi',category:'Network',icon:'Router',tag:'Intel Wi-Fi',impact:'Ping stability',
    description:'Move your PC off crowded 2.4 GHz Wi-Fi when your router also offers 5 GHz.',
    detail:'Sets Preferred Band to 5 GHz in the Intel driver. 2.4 GHz is shared with neighbors, Bluetooth headsets, and controllers, which can cause lag spikes. Offered only while you are on 2.4 GHz and Rankly finds a strong 5 GHz signal from the same network.',
    tradeoff:'A preference, not a lock: the driver can still choose 2.4 GHz. 5 GHz has a shorter range, so restore this if your connection gets worse. Ethernet is unaffected. Restart to activate or restore; Rankly leaves the live connection running.',
    restart:'Restart PC',primary:true,admin:true,minBuild:10240,hardware:'wifi-band',wifiSetting:wifiControls['wifi-5ghz'],
    source:'https://www.intel.com/content/www/us/en/support/articles/000005585/wireless/legacy-intel-wireless-products.html',
  },
  {
    id:'network-suite-off',name:'Killer and SmartByte off',category:'Network',icon:'Router',tag:'Troubleshooting',impact:'Lag & packet loss',
    description:'Try this for lag, packet loss, or slow uploads on PCs with a preinstalled network booster.',
    detail:'Stops the background traffic managers in Killer, Intel Connectivity Performance Suite, and Dell SmartByte. Riot and Intel both suggest stopping the Killer service for connection or CPU problems. Your network driver keeps working.',
    tradeoff:'The vendor app loses game priority and bandwidth controls and may show an error. Restore it if your connection gets worse. Vendor updates can turn the services back on. Updating the software can also fix the problem.',
    restart:'Restart PC',primary:true,admin:true,hardware:'network-suite',services:[...networkSuiteServices],
    source:'https://support.riotgames.com/en-us/riot/connectivity/disable-killer-network-service',
  },
  {
    id:'usb-stability',name:'USB disconnect fix',category:'Input',icon:'Mouse',tag:'Troubleshooting',impact:'Device stability',
    description:'Try this if USB devices disconnect after being idle.',detail:'Disables USB selective suspend and USB 3 link power saving while plugged in. Some USB 3 drives, hubs, docks, and network adapters handle these badly and drop out.',
    tradeoff:'Keep the default unless you have disconnects. This uses more power and is not an FPS boost.',restart:'Restart PC',primary:true,admin:true,powerSettings:powerControls['usb-stability'],
  },
  {
    id:'stay-awake',name:'Keep your setup awake',category:'Gaming',icon:'Monitor',tag:'Optional',impact:'Gaming sessions',
    description:'Prevent idle display-off, sleep, and hibernation while plugged in.',detail:'Keeps long controller sessions and game downloads from being interrupted by idle timers.',
    tradeoff:'Your screen and PC stay on until you turn them off. Battery timers stay unchanged.',restart:'Instant',primary:true,admin:true,powerSettings:powerControls['stay-awake'],
  },
  {
    id:'power-button-guard',name:'Power and sleep button guard',category:'Gaming',icon:'PlugZap',tag:'Optional',impact:'Fewer interruptions',
    description:'Stop a bumped power button or Sleep key from ending your game.',
    detail:'Sets the power and sleep buttons to Do nothing while plugged in. Helps most on laptops and keyboards where these keys sit next to ones you use in games.',
    tradeoff:'Shut down from the Start menu instead. Holding the power button still forces the PC off, without saving your work. Closing a laptop lid and battery behavior stay unchanged. Saved in your current power plan, so switch plans first. Not an FPS boost.',
    restart:'Instant',primary:true,admin:true,requireAllPowerSettings:true,powerSettings:powerControls['power-button-guard'],
    source:'https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/power-button-and-lid-settings-power-button-action',
  },
  {
    id:'bluetooth-aac-off',name:'Bluetooth AAC off',category:'Gaming',icon:'SlidersHorizontal',tag:'Bluetooth audio',impact:'Sound delay',
    description:'Try this if Bluetooth headphones lag behind or crackle in games.',
    detail:'Windows 11 picks the AAC codec before aptX and SBC when your headset supports it. AAC adds more delay by design. With it off, Windows uses aptX or SBC instead. Most likely to help headsets that also support aptX.',
    tradeoff:'Music can sound slightly worse, mainly on AirPods and other AAC headsets without aptX. Results depend on the headset. Wired and 2.4 GHz headsets are still much faster. Uses a Windows value Microsoft does not document. Applies to all Bluetooth audio.',
    restart:'Restart PC',primary:true,admin:true,minBuild:22000,hardware:'bluetooth-audio',
    operations:[reg('HKLM:\\SYSTEM\\CurrentControlSet\\Services\\BthA2dp\\Parameters','BluetoothAacEnable',0)],
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio',
  },
  {
    id:'bluetooth-stereo',name:'Bluetooth stereo lock',category:'Gaming',icon:'SlidersHorizontal',tag:'Separate mic only',impact:'Game audio',
    description:'Keep Bluetooth headphones in stereo during voice chat. Turns off their microphone.',
    detail:'When a game or chat app opens a Bluetooth headset for calls, Windows drops it to muffled mono sound. This disables the Windows service for that call mode. Only for players who talk through another microphone.',
    tradeoff:'Bluetooth headset microphones stop working until restored. Headset call buttons, battery level, and Phone Link calls may stop too. Restore this if a headset will not connect. Reconnect the headset after changing it.',
    restart:'Reconnect headset',primary:true,admin:true,hardware:'bluetooth-calls',services:[...bluetoothCallServices],
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio',
  },
  {
    id:'monitor-sound-awake',name:'Monitor and TV sound fix',category:'Gaming',icon:'SlidersHorizontal',tag:'HDMI / DisplayPort',impact:'Game audio',
    description:'Stop the start of a sound being cut off after a few quiet seconds.',
    detail:'Some graphics and PC audio drivers put the sound output to sleep after a few silent seconds; NVIDIA waits 4. Waking it can clip the next sound, such as a voice chat ping. This turns that timer off while plugged in.',
    tradeoff:'For speakers or headphones connected through a monitor, TV, or PC audio jack. Not for USB or Bluetooth headsets. Uses a little more power. A graphics driver update can turn the timer back on. A TV that sleeps by itself can still clip. Not an FPS boost.',
    restart:'Restart PC',primary:true,admin:true,hardware:'audio-idle',audioIdle:true,
    source:'https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-device-class-inactivity-timer-implementation',
  },
  {
    id:'hdd-readiness',name:'Keep game drives ready',category:'CPU & power',icon:'HardDrive',tag:'Hard drives',impact:'Drive readiness',
    description:'Stop idle hard drives from spinning down while plugged in.',detail:'Disables the idle disk power-off timer on PCs with a detected mechanical drive.',
    tradeoff:'Mechanical drives stay spinning and use more power. This provides no SSD speed boost.',restart:'Instant',primary:true,admin:true,hardware:'hdd',powerSettings:powerControls['hdd-readiness'],
  },
  {
    id:'lean-services',name:'Lean Windows services',category:'Windows',icon:'Layers',tag:'Aggressive',impact:'Background CPU & disk',
    description:'Stop search indexing, app preloading, and diagnostic telemetry.',detail:'Stops and disables Windows Search, SysMain, and Connected User Experiences and Telemetry when installed.',
    tradeoff:'File and Outlook searches can slow down, apps may start slower, and background diagnostics are reduced. Stays disabled until restored.',restart:'Instant',primary:true,admin:true,aggressive:true,services:[...leanServices],
  },
  {
    id:'intel-usage-off',name:'Intel usage reporting off',category:'Windows',icon:'Layers',tag:'Troubleshooting',impact:'Background CPU',
    description:'Stop Intel\'s background data collector, which uses a lot of CPU on some PCs.',
    detail:'Stops the System Usage Report services of the Intel Computing Improvement Program, an optional extra that some Intel driver tools install. Your Intel drivers keep working.',
    tradeoff:'Little or no gain if the collector is idle on your PC. Intel updates can turn it back on. Uninstalling Intel Computing Improvement Program in Windows does the same permanently.',
    restart:'Instant',primary:true,admin:true,hardware:'intel-usage',services:[...intelUsageServices],
    source:'https://www.intel.com/content/www/us/en/support/articles/000038259/software/software-applications.html',
  },
  {
    id:'browser-background',name:'Browser background control',category:'Windows',icon:'PanelsTopLeft',tag:'Aggressive',impact:'Background apps',
    description:'Stop Edge and Chrome from lingering after you close them.',detail:'Turns off Edge startup boost and background app mode in Edge and Chrome.',
    tradeoff:'Closed-browser apps and notifications stop. Browsers may open slower and show a managed-settings label.',restart:'Restart browser',primary:true,admin:true,aggressive:true,hardware:'browser',
    operations:[reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge','StartupBoostEnabled',0),reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge','BackgroundModeEnabled',0),reg('HKLM:\\SOFTWARE\\Policies\\Google\\Chrome','BackgroundModeEnabled',0)],
  },
  {
    id:'chrome-memory-saver',name:'Chrome tab memory saver',category:'Windows',icon:'MemoryStick',tag:'Low RAM',impact:'Free RAM',
    description:'Free the memory of Chrome tabs you have not opened for about 2 hours.',
    detail:'Turns on Chrome Memory Saver at its Maximum level. Helps PCs with 8 to 16 GB of RAM that keep Chrome open behind a game.',
    tradeoff:'Freed tabs reload when you open them. Pinned tabs and tabs with audio, calls, or downloads are kept. No gain in the first 2 hours or on PCs with RAM to spare. Chrome locks this option and shows a managed-settings label until restored.',
    restart:'Restart browser',primary:true,admin:true,hardware:'chrome',
    operations:[reg('HKLM:\\SOFTWARE\\Policies\\Google\\Chrome','HighEfficiencyModeEnabled',1),reg('HKLM:\\SOFTWARE\\Policies\\Google\\Chrome','MemorySaverModeSavings',2)],
    source:'https://support.google.com/chrome/answer/12929150?hl=en',
  },
  {
    id:'onedrive-off',name:'OneDrive sync off',category:'Windows',icon:'Download',tag:'Aggressive',impact:'Background sync',
    description:'Disable OneDrive syncing and its Windows integration.',detail:'Prevents OneDrive file synchronization across this PC until you restore the setting. Keep needed files downloaded locally first.',
    tradeoff:'Cloud-only files and OneDrive access may be unavailable. File backups and changes stop syncing until restored.',restart:'Sign out',primary:true,admin:true,aggressive:true,minBuild:10240,proOnly:true,hardware:'onedrive',
    operations:[reg('HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\OneDrive','DisableFileSyncNGSC',1)],
  },
  {
    id:'memory-integrity-off',name:'Memory Integrity off',category:'CPU & power',icon:'Cpu',tag:'Aggressive',impact:'CPU overhead',
    description:'Turn off Memory Integrity to remove its CPU overhead.',detail:'Disables Windows hypervisor-protected code integrity directly. A restart is required; other virtualization features stay as configured.',
    tradeoff:'Reduces kernel protection. Some anti-cheat systems require it enabled. FPS gains depend on the PC and game.',restart:'Restart PC',primary:true,admin:true,aggressive:true,minBuild:10240,hardware:'memory-integrity',
    operations:[reg(MEMORY_INTEGRITY_PATH,'Enabled',0)],
  },
  {
    id:'windows-cleanup', name:'Windows cleanup', category:'Windows', icon:'Sparkles', tag:'Optional', impact:'Less clutter',
    description:'Turn off Windows ads, tips, welcome screens, and suggestions.',
    detail:'Combines Windows promotional content and ad-personalization settings into one cleanup.',
    tradeoff:'Reduces clutter; it is not an FPS boost.',
    restart:'Sign out', primary:false,
    operations:operations('advertising','tailored','tips','welcome','suggestions'),
  },
];

// These are Windows shortcuts, not counted or presented as tweaks.
export const guides = [
  { id:'game-audio',name:'Game audio setup',category:'Gaming',icon:'SlidersHorizontal',description:'Check voice-chat volume drops and device audio effects.',detail:'If Windows lowers game volume during calls, use the Keep game volume in calls tweak. Chat apps may have separate attenuation settings. For crackling or distorted output, select the affected playback device and try Audio enhancements Off if available. On Windows 10, use Playback → device Properties → Enhancements. This can change the sound, so restore the option if it does not help. Note your original choices and undo changes on the same pages; manual Windows changes are not saved in Rankly Recovery. These are sound troubleshooting options, with no claimed FPS gain.',uri:'ms-settings:sound',source:'https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-attenuation' },
  { id:'notifications',name:'Notification settings',category:'Gaming',icon:'BellOff',description:'Choose quiet time and notification exceptions, including on Windows Home.',detail:'On Windows 11, expand Turn on do not disturb automatically and review When playing a game and the priority exceptions. On Windows 10, open System → Focus assist and review Automatic rules. Rules may already be enabled. These options reduce interruptions, not improve FPS. Restore Quiet app notifications in Rankly first if applied. Changes made in Windows Settings are not backed up by Rankly; change them back on the same Windows page.',uri:'ms-settings:notifications',source:'https://support.microsoft.com/en-us/windows/experience/notifications-and-do-not-disturb-in-windows' },
  { id:'graphics',name:'Graphics setup',category:'Graphics',icon:'Monitor',description:'GPU choice, display refresh rate, and windowed gaming.',detail:'Choose your gaming GPU in Graphics settings. On Windows 11, review windowed game optimizations. Set your monitor’s refresh rate in Display → Advanced display.',uri:'ms-settings:display-advancedgraphics',source:'https://support.microsoft.com/en-US/Windows/Hardware/Display-Graphics/optimizations-for-windowed-games-in-windows-11' },
  { id:'refresh-rate',name:'Refresh rate',category:'Graphics',icon:'Monitor',description:'Run your monitor at its highest refresh rate.',detail:'In Advanced display, choose your gaming monitor and pick the highest refresh rate listed. Windows asks you to keep the change and switches back on its own if the screen goes blank. If your monitor’s advertised rate is missing, use DisplayPort or the cable that came with the monitor and check its on-screen menu. Changes made in Windows Settings are not backed up by Rankly; change them back on the same page.',uri:'ms-settings:display-advanced' },
  { id:'startup',name:'Startup apps',category:'Windows',icon:'Layers',description:'Choose which apps launch with Windows.',detail:'Turn off launchers and apps you do not need at sign-in. Keep security and device software you rely on.',uri:'ms-settings:startupapps' },
  { id:'storage',name:'Storage cleanup',category:'Windows',icon:'HardDrive',description:'Free space with Windows Storage settings.',detail:'Review temporary files before deleting them. Keep Downloads and shader caches unless you intend to remove them.',uri:'ms-settings:storagesense' },
  { id:'network-adapter',name:'Network settings',category:'Network',icon:'Network',description:'Manage your connection and adapter.',detail:'Use Ethernet when possible and pause large downloads while playing. Changing DNS does not guarantee lower game ping.',uri:'ms-settings:network-status' },
  { id:'updates',name:'Windows & drivers',category:'Windows',icon:'RefreshCw',description:'Keep your system and drivers up to date.',detail:'Check for Windows updates and install GPU drivers from your GPU vendor. Schedule updates outside your gaming sessions.',uri:'ms-settings:windowsupdate' },
];

// Withdrawn from the library because Windows Settings already offers them; kept
// so backups made with earlier versions still restore.
export const retiredCatalogTweaks = Object.freeze([
  { id:'windowed-vrr',name:'Variable refresh for more games',minBuild:18362,hardware:'vrr',
    operations:[reg('HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences','DirectXUserGlobalSettings','VRROptimizeEnable=1;','String','semicolon')] },
]);
export const recoveryTweaks = [...tweaks,...retiredCatalogTweaks,...legacyV11Tweaks,...legacyTweaks.filter(old=>!tweaks.some(t=>t.id===old.id))];
function select(ids,catalog) {
  if (!Array.isArray(ids) || ids.length<1 || ids.length>catalog.length || ids.some(id=>typeof id!=='string'||!catalog.some(t=>t.id===id)) || new Set(ids).size!==ids.length) throw new Error('Choose valid, unique tweaks from the library.');
  return ids.map(id=>catalog.find(t=>t.id===id));
}
export const validateTweakIds = ids => select(ids,tweaks);
export const validateRecoveryIds = ids => select(ids,recoveryTweaks);
