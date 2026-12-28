// A reachable status endpoint is only a prerequisite; never stop working state
// or write configuration before a successful probe and local stop confirmation.
export async function performServerSwitch({target,getCurrent,probe,stop,commit}){
  const original=getCurrent();
  if(!await probe(target))return 'probe_failed';
  if(getCurrent()!==original)return 'changed';
  if(target!==original&&!await stop())return 'cancelled';
  if(getCurrent()!==original)return 'changed';
  commit();
  return 'saved';
}
