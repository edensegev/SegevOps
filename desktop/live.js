'use strict';
let liveRows=[],loadedBusiness='';
const selectedBusiness=()=>$('performanceGroup').value;
function liveForm(){
 const stripe=$('liveProvider').value==='stripe';
 $('liveRefWrap').hidden=stripe;$('liveDedicatedWrap').hidden=!stripe;
 $('liveHelp').textContent=stripe?'Use a live restricted rk_live_ key with read access to balance transactions. Dedicated account only. Shows 30 complete UTC days of charges less refunds, before fees; not accounting revenue or paid-user counts.':'Deploy the documented segevops-metrics Edge Function and restricted SQL reporting RPC. Use its dedicated 64-character hexadecimal token, not a Supabase service-role key. Paid users appear only when the app implements an authoritative entitlement count.';
}
function renderLive(){
 const target=$('liveReadings');target.replaceChildren();const group=selectedBusiness();
 $('liveSave').disabled=!native||busy||!group;$('liveRefresh').disabled=!native||busy||!group;$('liveSecret').disabled=!native||busy;
 if(!native){target.append(el('p','notice','Live reporting requires the installed Windows application.'));return;}
 if(loadedBusiness!==group){target.append(el('p','notice','Load connections for the selected business.'));return;}
 if(!liveRows.length)target.append(el('p','notice','No reporting connections configured for this business. Counts are unavailable, not zero.'));
 for(const r of liveRows){
  const box=el('div','activity-item',''),name=r.provider==='supabase'?'Supabase reporting':'Stripe payment activity';
  box.append(el('strong','',name),el('small','',r.credential_saved?'Reporting credential saved':'Credential missing'));
  if(r.last_success)box.append(el('small','','Last successful sync: '+new Date(r.last_success).toLocaleString()));
  if(r.last_error)box.append(el('p','activity-error',r.last_error+' · previous successful values, if present, are stale.'));
  if(r.reading){
   box.append(el('small','',r.reading.period));
   const cards=el('div','metrics performance-metrics','');
   for(const m of r.reading.figures){const card=el('div','metric','');let value=new Intl.NumberFormat().format(m.value);
    if(m.currency){try{const f=new Intl.NumberFormat(undefined,{style:'currency',currency:m.currency});value=f.format(m.value/10**f.resolvedOptions().maximumFractionDigits);}catch{value=m.value+' '+m.currency+' minor units';}}
    card.append(el('span','',m.label),el('b','performance-value',value));cards.append(card);}
   if(r.provider==='supabase'&&!r.reading.figures.some(m=>m.label==='Paying users')){const card=el('div','metric','');card.append(el('span','','Paying users'),el('b','','—'),el('small','','Entitlement reporting not configured'));cards.append(card);}
   if(!r.reading.figures.length)box.append(el('small','','No charge/refund balance entries returned for this period; currency unknown.'));
   box.append(cards);
  }
  const actions=el('div','actions detail-actions',''),sync=el('button','primary','Sync now'),remove=el('button','secondary','Disconnect');
  sync.disabled=busy||!r.credential_saved;remove.disabled=busy;
  sync.onclick=()=>run(async()=>{try{await invoke('sync_live_connection',{business:group,provider:r.provider});message('Reporting data refreshed.');}finally{await readLive(group);}});
  remove.onclick=()=>{if(confirm('Remove this reporting credential and its cached aggregate results?'))run(async()=>{await invoke('remove_live_connection',{business:group,provider:r.provider});await readLive(group);message('Reporting connection removed.');});};
  actions.append(sync,remove);box.append(actions);target.append(box);
 }
}
async function readLive(group){if(!native||!group)return;const rows=await invoke('list_live_connections',{business:group});if(group===selectedBusiness()){liveRows=rows;loadedBusiness=group;renderLive();}window.invalidateFleet?.();}
window.renderLive=renderLive;
window.loadLive=()=>{const group=selectedBusiness();if(native&&group&&!busy)run(async()=>{await readLive(group);});};
$('liveProvider').onchange=liveForm;
$('liveRefresh').onclick=window.loadLive;
$('performanceGroup').addEventListener('change',()=>{loadedBusiness='';liveRows=[];renderLive();window.loadLive();});
$('liveConfig').onsubmit=e=>{e.preventDefault();if(!native||busy)return;const business=selectedBusiness(),provider=$('liveProvider').value,projectRef=$('liveRef').value.trim(),secret=$('liveSecret').value.trim(),dedicatedAccount=$('liveDedicated').checked;
 $('liveSecret').value='';if(!business||!secret)return;
 if(!confirm('Save this read-only reporting credential for '+business+'? Any previous cached live result for this provider will be cleared.'))return;
 run(async()=>{await invoke('save_live_connection',{business,provider,projectRef,secret,dedicatedAccount});await readLive(business);message('Reporting credential saved locally. Click Sync now to test.');});};
liveForm();renderLive();
