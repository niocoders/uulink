export function loadHostReminder(storage: Pick<Storage, 'getItem'>): boolean;
export function saveHostReminder(storage: Pick<Storage, 'setItem' | 'removeItem'>, enabled: boolean): boolean;
type Session = {serverUrl:string;token:string;allowInsecureHttp:boolean};
type HostStatus = {running:boolean;stopping:boolean;active_viewers:number};
type Result = 'busy'|'login_required'|'origin_unapproved'|'not_idle'|'session_changed'|'cancelled'|'started';
export function requestHostStart(options: {
  session: () => Session | null;
  status: () => Promise<HostStatus | null>;
  confirm: (serverUrl: string) => boolean;
  start: (args: Session & {accessPassword:string;confirmed:boolean}) => Promise<void>;
}): Promise<Result>;
export function withHostStartBlocked<T>(operation: () => Promise<T>): Promise<T>;
