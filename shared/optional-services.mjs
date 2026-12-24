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

// Bluetooth Audio Gateway: the Hands-Free (headset microphone) side of Windows.
export const bluetoothCallServices = Object.freeze(['BTAGService']);
