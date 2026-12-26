// Fixed service lists for single-purpose switches, separate from Lean Windows
// services. Drivers are never touched. Helpers come before the main service,
// and restoring runs in the opposite order.

// Traffic managers that some PC makers preinstall (Killer, Intel Connectivity
// Performance Suite, Dell SmartByte). Network adapters work without them.
export const networkSuiteServices = Object.freeze([
  'Killer Analytics Service', 'Killer Network Service',
  'Intel Analytics Service', 'Intel Provider Data Helper Service', 'Intel Connectivity Network Service',
  'SmartByte Analytics Service', 'SmartByte Network Service x64',
]);

// Intel Computing Improvement Program (System Usage Report): an optional data
// collector that some Intel driver tools install. No driver depends on it.
export const intelUsageServices = Object.freeze([
  'Intel(R) SUR QC SAM', 'USER_ESRV_SVC_QUEENCREEK', 'SystemUsageReportSvc_QUEENCREEK', 'ESRV_SVC_QUEENCREEK',
]);

// Bluetooth Audio Gateway: the Hands-Free (headset microphone) side of Windows.
export const bluetoothCallServices = Object.freeze(['BTAGService']);
