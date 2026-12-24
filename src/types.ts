export interface SystemInfo {
  os: string; build: string; cpu: string; cores: number; threads: number;
  memoryTotal: number; memoryFree: number; diskTotal: number; diskFree: number;
  laptop: boolean; administrator: boolean; gpus: {Name: string; DriverVersion: string; CurrentRefreshRate: number}[];
  adapters: {Name: string; InterfaceDescription: string; LinkSpeed: string}[];
  powerPlan: string; scannedAt: string; appVersion: string;
}
export interface TweakState { pending?:boolean; label?:string; enabled:boolean; available:boolean; reason?:string; current:{exists?:boolean;value?:unknown}[] }
export interface HistoryEntry { id: string; date: string; ids: string[]; names: string[]; status: string; restorable?:boolean; restoredAt?: string; error?: string }
export interface CheckupFinding { id:string; state:'warn'|'ok'; icon:string; title:string; detail:string; guide?:string; action?:string; tweak?:string; tweakAction?:string }
export interface Checkup { findings:CheckupFinding[]; checkedAt:string|null }
export interface Status { system: SystemInfo|null; states: Record<string,TweakState>; history?: HistoryEntry[]; checkup?: Checkup|null; errors?: string[] }
export interface NetworkResult { target: string; testedAt: string; samples: (number|null)[] }
export interface SessionApp { token:string; name:string; processCount:number; memoryMB:number }
export interface CloseAppsResult { closedProcesses:number; skippedProcesses:number; failedProcesses:number }
export interface UpdateInfo { current:string; latest:string|null; newer:boolean; url:string|null; publishedAt:string|null; checkedAt:string }
export type NativeResult<T> = {ok:true; data:T} | {ok:false; error:string};
/** A refresh rate being tried. It switches back unless the user keeps it in time. */
export interface DisplayTrial { hz:number; previous:number; seconds:number; warning:string|null }
export interface NativeBridge {
  sessionApps():Promise<NativeResult<SessionApp[]>>;
  closeApps(tokens:string[]):Promise<NativeResult<CloseAppsResult>>;
  status():Promise<NativeResult<Status>>;
  apply(ids:string[]):Promise<NativeResult<unknown>>;
  restore(id:string):Promise<NativeResult<unknown>>;
  onDisplayTrial(show:(trial:DisplayTrial)=>void):()=>void;
  answerDisplayTrial(keep:boolean):Promise<NativeResult<void>>;
  network(target:string):Promise<NativeResult<NetworkResult>>;
  openSettings(id:string):Promise<NativeResult<void>>;
  openSource(id:string):Promise<NativeResult<void>>;
  exportReport():Promise<NativeResult<string|null>>;
  checkUpdate():Promise<NativeResult<UpdateInfo>>;
  installUpdate():Promise<NativeResult<void>>;
  windowControl(action:string):Promise<NativeResult<void>>;
}
declare global { interface Window { rankly?: NativeBridge } }
