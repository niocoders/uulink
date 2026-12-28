export interface StreamPolicy {default_fps:number;default_quality:number;max_fps:number;max_quality:number;max_bitrate_mbps:number}
export interface StreamTarget {fps:number;quality:number;scale:number;bitrate_mbps:number}
export interface FrameSample {seconds:number;received:number;rendered:number;replaced:number;mbps:number}
export function streamLadder(policy:StreamPolicy):StreamTarget[];
export class AdaptiveStream {constructor(policy:StreamPolicy);reset(policy:StreamPolicy):StreamTarget;readonly target:StreamTarget;resetSamples():void;observe(sample:FrameSample):StreamTarget|null;}
export class FrameWindow {constructor();reset():void;arrival(bytes:number):void;draw():void;replace():void;take(seconds:number):FrameSample;}
