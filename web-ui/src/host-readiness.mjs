// Local host start is always user-initiated and scoped to the current login.
// Persist only the visibility preference, never a grant, token or server credential.
const REMINDER_KEY = 'uulink_host_readiness_reminder_v1';
export function loadHostReminder(storage) {
  try { return storage.getItem(REMINDER_KEY) === '1'; } catch { return false; }
}
export function saveHostReminder(storage, enabled) {
  try { if (enabled === true) storage.setItem(REMINDER_KEY, '1'); else storage.removeItem(REMINDER_KEY); return true; }
  catch { return false; }
}
let pending = null;
let blocks = 0;
let transitionTail = Promise.resolve();
function sameSession(a, b) {
  return Boolean(a && b && a.serverUrl === b.serverUrl && a.token === b.token &&
    a.allowInsecureHttp === b.allowInsecureHttp);
}
function idleHost(status) {
  return status && status.running === false && status.stopping === false &&
    status.active_viewers === 0;
}
export async function requestHostStart(options) {
  if (blocks || pending) return 'busy';
  const run = async () => {
    const session = options.session();
    if (!session?.token || !session.serverUrl) return 'login_required';
    if (!session.allowInsecureHttp) return 'origin_unapproved';
    const status = await options.status();
    if (!idleHost(status)) return 'not_idle';
    // Logout, address changes and duplicate requests cannot slip between check and confirmation.
    if (blocks || !sameSession(session, options.session())) return 'session_changed';
    const approved = options.confirm(session.serverUrl);
    if (approved !== true) return 'cancelled';
    if (blocks || !sameSession(session, options.session())) return 'session_changed';
    await options.start({
      serverUrl: session.serverUrl, token: session.token, accessPassword: '',
      confirmed: true, allowInsecureHttp: session.allowInsecureHttp,
    });
    return 'started';
  };
  // Delay entry by a microtask so the pending lock exists even for synchronous errors.
  pending = Promise.resolve().then(run);
  try { return await pending; } finally { pending = null; }
}
// A pause/logout/address change waits for in-flight startup, prevents new consent requests,
// and then performs the stop (or aborts the transition if stopping failed).
export async function withHostStartBlocked(operation) {
  blocks++;
  const previous = transitionTail;
  let release;
  transitionTail = new Promise(resolve => { release = resolve; });
  try {
    await previous;
    if (pending) { try { await pending; } catch { /* original start caller reports errors */ } }
    return await operation();
  } finally { blocks--; release(); }
}
