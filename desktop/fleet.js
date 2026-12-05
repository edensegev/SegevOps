'use strict';
let fleetConnections=new Map(),fleetLoaded=false,fleetLoadedAt=null,fleetLoadError='',fleetFilter='';
function fleetMoney(value,currency){
 try{const f=new Intl.NumberFormat(undefined,{style:'currency',currency});return f.format(value/10**f.resolvedOptions().maximumFractionDigits);}catch{return value+' '+currency+' minor units';}
}
function fleetCount(value){return new Intl.NumberFormat().format(value);}
function fleetDate(s){return s?new Date(s).toLocaleString():'Not synced';}
function fleetFresh(r){return !!r?.reading&&r.credential_saved&&!r.last_error&&!!r.last_success&&Date.now()-Date.parse(r.last_success)<86400000;}
function fleetLatest(group,metric){
 const rows=businessMetrics.filter(m=>m.business===group&&m.metric===metric);
 if(!rows.length)return [];
 const sorted=rows.slice().sort((a,b)=>b.period_end.localeCompare(a.period_end)||b.period_start.localeCompare(a.period_start));
 const first=sorted[0];
 return sorted.filter(m=>m.period_start===first.period_start&&m.period_end===first.period_end);
}
function fleetImported(group,metric){
 const rows=fleetLatest(group,metric);
 return rows.map(m=>({value:m.currency?fleetMoney(m.value,m.currency):fleetCount(m.value),detail:m.source+' · '+m.period_start+' – '+m.period_end,tone:'cached'}));
}
function fleetLive(group,provider,label){
 const r=(fleetConnections.get(group)||[]).find(x=>x.provider===provider);
 if(!r)return [];
 return (r.reading?.figures||[]).filter(m=>m.label===label).map(m=>({value:m.currency?fleetMoney(m.value,m.currency):fleetCount(m.value),detail:(fleetFresh(r)?'Synced':'Stale')+' · '+fleetDate(r.last_success)+' · '+r.reading.period,tone:fleetFresh(r)?'fresh':'stale'}));
}
function fleetMetric(label,values,fallback){
 const card=el('div','fleet-metric','');card.append(el('span','fleet-label',label));
 if(!values.length){card.append(el('b','fleet-number','—'),el('small','fleet-meta',fallback));return card;}
 for(const x of values){card.append(el('b','fleet-number',x.value),el('small','fleet-meta '+x.tone,x.detail));}
 return card;
}
function fleetOpen(group){
 page('Performance');
 const select=$('performanceGroup');if([...select.options].some(x=>x.value===group)){select.value=group;select.dispatchEvent(new Event('change'));}
}
function fleetGroups(){
 const m=new Map();
 for(const p of projects){const name=groupName(p);if(!m.has(name))m.set(name,[]);m.get(name).push(p);}
 return [...m.entries()].sort(([a],[b])=>a.localeCompare(b));
}
function renderFleet(){
 const root=$('fleetRows'),stats=$('fleetStats');if(!root)return;
 root.replaceChildren();stats.replaceChildren();
 const groups=fleetGroups(),all=groups.flatMap(([name])=>fleetConnections.get(name)||[]);
 const healthy=all.filter(fleetFresh).length,attention=all.filter(r=>r.last_error||!r.credential_saved||(r.reading&&!fleetFresh(r))).length;
 const countGroups=groups.filter(([name])=>fleetLive(name,'supabase','Registered accounts').length>0||fleetImported(name,'users').length>0).length;
 for(const [label,value,detail] of [['Business groups',groups.length,'Local portfolio'],['User reporting',countGroups+' / '+groups.length,'Groups with user figures'],['Recently synced',fleetLoaded?healthy:'—','Successful within 24 hours'],['Needs attention',fleetLoaded?attention:'—','Stale, failed or missing credential']]){
  const c=el('div','fleet-summary','');c.append(el('span','',label),el('b','',String(value)),el('small','',detail));stats.append(c);
 }
 $('fleetStatus').textContent=!native?'Browser preview · no account data':fleetLoadError?'Local reload failed · '+fleetLoadError:fleetLoaded?'Local data loaded '+fleetDate(fleetLoadedAt):'Load local reporting data to begin.';
 $('fleetReload').disabled=!native||busy;
 const actionable=all.filter(r=>r.credential_saved).length;
 $('fleetSyncAll').disabled=!native||busy||!fleetLoaded||actionable===0;
 for(const [group,ps] of groups){
  if(fleetFilter&&!group.toLowerCase().includes(fleetFilter)&&!ps.some(p=>p.name.toLowerCase().includes(fleetFilter)))continue;
  const configured=fleetConnections.get(group)||[],fresh=configured.filter(fleetFresh).length;
  const section=el('section','fleet-product',''),head=el('div','fleet-product-head',''),identity=el('div','',''),links=el('div','fleet-links','');
  identity.append(el('h3','',group),el('small','fleet-sub',ps.length+' project record'+(ps.length===1?'':'s')));
  for(const [label,test] of [['GitHub',p=>p.source==='GitHub'],['Lovable',p=>!!p.lovable_url],['Domain',p=>!!p.domain]])if(ps.some(test))links.append(el('span','fleet-chip',label+' mapped'));
  const details=el('button','secondary fleet-open','View details');details.onclick=()=>fleetOpen(group);
  const status=el('span','fleet-status '+(configured.length&&fresh===configured.length?'fresh':configured.some(r=>r.last_error||!r.credential_saved)?'stale':''),!native?'Preview':!fleetLoaded?'Not loaded':configured.length?fresh+'/'+configured.length+' recently synced':'Reporting setup required');
  head.append(identity,links,status,details);section.append(head);
  const cards=el('div','fleet-metrics','');
  const fallback=metric=>fleetImported(group,metric);
  const prefer=(provider,label,metric)=>{const values=fleetLive(group,provider,label);return values.length?values:fallback(metric);};
  cards.append(
   fleetMetric('Registered users',prefer('supabase','Registered accounts','users'),'Connect reporting'),
   fleetMetric('Paying users',prefer('supabase','Paying users','paid_users'),'Entitlement data required'),
   fleetMetric('Revenue',fallback('revenue_minor'),'Revenue data required'),
   fleetMetric('Stripe payments',fleetLive(group,'stripe','Stripe charges less refunds (before fees)'),'30 complete UTC days'),
   fleetMetric('MRR',fallback('mrr_minor'),'Subscription data required'),
   fleetMetric('Web visitors',fallback('visitors'),'Analytics not imported'),
   fleetMetric('Page views',fallback('pageviews'),'Analytics not imported')
  );section.append(cards);root.append(section);
 }
 if(!root.children.length)root.append(el('div','empty',groups.length?'No matching business groups.':'Import repositories or add projects to populate the command centre.'));
}
async function loadFleet(){
 if(!native)return;
 try{
  const [metrics,connections]=await Promise.all([invoke('list_business_metrics'),invoke('list_portfolio_connections')]);
  businessMetrics=metrics;fleetConnections=new Map(connections.map(r=>[r.business,r.connections]));
  fleetLoaded=true;fleetLoadedAt=new Date().toISOString();fleetLoadError='';
 }catch(e){fleetLoadError=typeof e==='string'?e:'Could not read local reporting data';throw e;}
 finally{renderFleet();}
}
window.renderFleet=renderFleet;
window.loadFleet=()=>{if(native&&!busy)run(loadFleet);else renderFleet();};
window.invalidateFleet=()=>{fleetLoaded=false;fleetConnections.clear();renderFleet();};
$('fleetSearch').oninput=e=>{fleetFilter=e.target.value.trim().toLowerCase();renderFleet();};
$('fleetReload').onclick=window.loadFleet;
$('fleetSyncAll').onclick=()=>{
 if(!native||busy||!fleetLoaded)return;
 const jobs=[...fleetConnections].flatMap(([business,rs])=>rs.filter(r=>r.credential_saved).map(r=>({business,provider:r.provider})));
 if(!jobs.length)return;
 if(jobs.length>30){message('More than 30 configured connections. Sync individual business groups instead.',true);return;}
 if(!confirm('Refresh '+jobs.length+' configured read-only reporting connections? Provider usage and rate limits may apply.'))return;
 run(async()=>{
  let ok=0,failed=0;
  for(let i=0;i<jobs.length;i+=3){
   const chunk=await Promise.allSettled(jobs.slice(i,i+3).map(j=>invoke('sync_live_connection',j)));
   ok+=chunk.filter(r=>r.status==='fulfilled').length;failed+=chunk.filter(r=>r.status==='rejected').length;
   message('Reporting sync: '+(ok+failed)+' / '+jobs.length+' completed.');
  }
  await loadFleet();message(ok+' reporting connections refreshed; '+failed+' failed. Review individual statuses.',failed>0);
 });
};
renderFleet();
