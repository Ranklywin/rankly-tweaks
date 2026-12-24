// Concrete, documented Windows power settings. Only AC values are changed.
const cpu='54533251-82be-4824-96c1-47b60b740d00';
const disk='0012ee47-9041-4b5d-9b77-535fba8b1442';
const usb='2a737441-1930-4402-8d77-b2bebba308a3';
const setting=(subgroup,setting,value)=>({subgroup,setting,value});
// On CPUs with P-cores and E-cores, Windows keeps separate "Processor Power
// Efficiency Class 1" values for the faster cores. These apply only there.
const hybrid=(subgroup,option,value)=>({...setting(subgroup,option,value),hybrid:true});
export const powerControls={
  'performance-power':[
    setting(cpu,'be337238-0d82-4146-a960-4f3749d470c7',2),
    setting(cpu,'36687f9e-e3a5-4dbf-b1dc-15eb381c6863',0),
    setting(cpu,'bc5038f7-23e0-4960-96da-33abaf5935ec',100),
    setting('501a4d13-42af-4429-9fd1-a8218c268e20','ee12f906-d277-404b-b6da-e5fa1a576df5',0),
    // P-core energy preference and maximum state, matching the two lines above.
    hybrid(cpu,'36687f9e-e3a5-4dbf-b1dc-15eb381c6864',0),
    hybrid(cpu,'bc5038f7-23e0-4960-96da-33abaf5935ed',100),
  ],
  'core-parking':[setting(cpu,'0cc5b647-c1df-4637-891a-dec35c318583',100)],
  'active-cooling':[setting(cpu,'94d3a615-a899-4ac5-ae2b-e4d8f634367f',1)],
  'nvme-latency':[
    setting(disk,'fc95af4d-40e7-4b6d-835a-56d131dbc80e',0),
    setting(disk,'dbc9e238-6de9-49e3-92cd-8c2b4946b472',0),
  ],
  'sata-link-power':[setting(disk,'0b2d69d7-a2a1-449c-9680-f91c70521c60',0)],
  'wifi-performance':[setting('19cbb8fa-5279-450e-9fac-8a3d5fedd0c1','12bbebe6-58d6-4636-95bb-3217ef867c1a',0)],
  'usb-stability':[
    setting(usb,'48e6b7a6-50f5-4782-a5d4-53bb8f07e226',0),
    // USB 3 link power management: 0 = never use the U1/U2 low-power link states.
    setting(usb,'d4e98f31-5ffe-4ce1-be31-1b38b384c009',0),
  ],
  // Power button and sleep button actions: 0 = do nothing. The lid is left alone.
  'power-button-guard':[
    setting('4f971e89-eebd-4455-a8de-9e59040e7347','7648efa3-dd9c-4e3e-b566-50f929386280',0),
    setting('4f971e89-eebd-4455-a8de-9e59040e7347','96996bc0-ad50-47ec-923b-6f41874dd9eb',0),
  ],
  'stay-awake':[
    setting('7516b95f-f776-4464-8c53-06167f40cc99','3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e',0),
    setting('238c9fa8-0aad-41ed-83f4-97be242c8f20','29f6c1db-86da-48c5-9fdb-f2b67b1f44da',0),
    setting('238c9fa8-0aad-41ed-83f4-97be242c8f20','9d7815a6-7ee4-497e-8888-515a05f02364',0),
  ],
  'hdd-readiness':[setting('0012ee47-9041-4b5d-9b77-535fba8b1442','6738e2c4-e8a5-4a42-b16a-e040e769756e',0)],
  // Hidden SCHEDPOLICY: 2 = Prefer performant processors for long-running threads.
  'hybrid-pcore':[setting(cpu,'93b8b6dc-0698-4d1c-9ee4-0644e900c85d',2)],
};

// Driver keywords are used instead of localized display names.
export const networkControls={
  'ethernet-idle-sleep':[{keyword:'*SelectiveSuspend',value:['0'],required:true}],
  'ethernet-optimization':[
    {keyword:'*InterruptModeration',value:['0']},
    {keyword:'*EEE',value:['0']},
    // Intel NDIS drivers without the standard *EEE keyword use their own name for it.
    {keyword:'EEELinkAdvertisement',value:['0']},
    {keyword:'EnableGreenEthernet',value:['0']},
    {keyword:'*RSS',value:['1']},
  ],
};
