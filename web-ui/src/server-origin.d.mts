type ConsentStorage={getItem:(key:string)=>string|null;setItem:(key:string,value:string)=>void};
export function normalizeServerUrl(raw:string):string;
export function needsHttpConsent(raw:string):boolean;
export function httpConsentGranted(raw:string,storage:ConsentStorage):boolean;
export function confirmHttpConsent(raw:string,storage:ConsentStorage,confirm:(origin:string)=>boolean):boolean;
