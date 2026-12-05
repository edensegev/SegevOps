'use strict';
let businessMetrics=[];
const metricLabels=[['users','Registered users'],['paid_users','Paying users'],['new_users','New users'],['revenue_minor','Collected revenue'],['mrr_minor','Monthly recurring revenue'],['visitors','Website visitors'],['pageviews','Page views']];
const groupName=p=>p.business||p.name;
function choose(select,values,empty){const previous=select.value;select.replaceChildren();if(!values.length){const opt=el('option','',empty);opt.value='';select.append(opt);return;}for(const v of values){const opt=el('option','',v);opt.value=v;select.append(opt);}if(values.includes(previous))select.value=previous;}
function renderBusiness(){
 const group=$('performanceGroup'),period=$('performancePeriod');
 choose(group,[...new Set(projects.map(groupName))].sort(),'No business projects');
 const data=businessMetrics.filter(m=>m.business===group.value);
 const key=m=>m.period_start+' to '+m.period_end;
 choose(period,[...new Set(data.map(key))].sort().reverse(),'No imported period');
 const selected=data.filter(m=>key(m)===period.value);
 const cards=$('performanceCards');cards.replaceChildren();
 for(const [metric,label] of metricLabels){
  const card=el('div','metric','');card.append(el('span','',label));
  const rows=selected.filter(m=>m.metric===metric);
  if(!rows.length)card.append(el('b','','—'),el('small','','Not available'));
  for(const m of rows){
   let value=String(m.value);
   if(m.currency){try{const f=new Intl.NumberFormat(undefined,{style:'currency',currency:m.currency});value=f.format(m.value/10**f.resolvedOptions().maximumFractionDigits);}catch{value=m.value+' minor units '+m.currency;}}
   else value=new Intl.NumberFormat().format(m.value);
   card.append(el('b','performance-value',value),el('small','',m.source));
  }
  cards.append(card);
 }
 const link=$('performanceLinks');link.replaceChildren();
 for(const p of projects.filter(p=>groupName(p)===group.value)){
  const row=el('div','activity-item lovable-row',''),left=el('div','','');left.append(el('strong','',p.name),el('small','',[p.repository_url,p.lovable_url,p.domain].filter(Boolean).join(' · ')||'Local project'));
  const detail=el('button','secondary','Details');detail.onclick=()=>window.openProject(p.id);row.append(left,detail);link.append(row);
 }
 window.renderLive?.();
 $('applySnapshot').disabled=!native||busy;$('snapshotJson').disabled=!native||busy;$('refreshMetrics').disabled=busy;
}
window.renderBusiness=renderBusiness;
window.loadBusiness=()=>{if(native)run(async()=>{businessMetrics=await invoke('list_business_metrics');renderBusiness();if(typeof readLive==='function')await readLive($('performanceGroup').value);});else renderBusiness();};
$('performanceGroup').onchange=renderBusiness;$('performancePeriod').onchange=renderBusiness;$('refreshMetrics').onclick=window.loadBusiness;
$('businessImport').onsubmit=e=>{e.preventDefault();if(!native||busy)return;const json=$('snapshotJson').value.trim();if(!json||json.length>1000000){message('Paste a valid snapshot under 1 MB.',true);return;}
 if(!confirm('Import these local mappings and replace metrics for matching business, period and currency? Existing conflicting project mappings are retained.'))return;
 run(async()=>{const report=await invoke('import_business_snapshot',{json});$('snapshotJson').value='';await refresh();businessMetrics=await invoke('list_business_metrics');window.invalidateFleet?.();const result=$('importReport');result.replaceChildren(el('p','','Imported '+report.mappings+' mappings and '+report.metrics+' metric records.'));for(const s of report.skipped)result.append(el('p','activity-error',s));message('Local snapshot imported. Review any skipped records below.');});};
renderBusiness();
