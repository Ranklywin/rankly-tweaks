// Intel describes these as access-point compatibility workarounds, not universal
// latency optimizations. Values are resolved from the driver's labelled
// enumeration by src-tauri/src/ops.rs.
//
// `otherKeywords` and `otherLabels` are the exact names other Intel drivers use
// for the same setting and choice. `from` limits a switch to PCs still on those
// choices, so a band somebody picked on purpose is never replaced.
export const wifiControls=Object.freeze({
  'wifi-smps':Object.freeze({keyword:'MIMOPowerSaveMode',target:'No SMPS'}),
  // Every Intel driver included with Windows calls it uAPSDSupport.
  'wifi-uapsd':Object.freeze({keyword:'uAPSDSupport',otherKeywords:Object.freeze(['uAPSD']),target:'Disabled'}),
  'wifi-scan-spikes':Object.freeze({keyword:'BgScanGlobalBlocking',target:'On Good RSSI'}),
  'wifi-5ghz':Object.freeze({
    keyword:'RoamingPreferredBandType',target:'3. Prefer 5GHz band',
    otherLabels:Object.freeze(['3. Prefer 5.2GHz band','Prefer 5GHz band','Prefer 5.2GHz band']),
    from:Object.freeze(['1. No Preference','No Preference']),
  }),
});
