'use strict';
let overviewDomains=null;
function overviewRow(label,detail){const row=el('div','brief-row','');row.append(el('strong','',label),el('small','',detail));return row;}
function refreshOpenButtons(){
 const p=projects.find(x=>x.id===selectedProject);
 const valid=p&&typeof p.repository_url==='string'&&p.repository_url.startsWith('https://github.com/');
 document.querySelectorAll('[data-open]').forEach(b=>{const k=b.dataset.open;b.disabled=!native||busy||!p||(k==='github'?!valid:k==='lovable'?!p.lovable_url:!p.domain);});
}
function renderOverview(){
 const target=$('overviewItems');target.replaceChildren();
 const businessCount=new Set(projects.map(p=>p.business).filter(Boolean)).size;
 target.append(overviewRow('Business groups',businessCount+' mapped · '+projects.filter(p=>!p.business).length+' ungrouped records'));
 const rows=native?overviewDomains:domainsPreview();
 if(rows===null)target.append(overviewRow('Domain attention','Refresh to load local records'));
 else{
  const due=rows.filter(r=>{const d=daysTo(r.renewal_date);return d!==null&&d<=30;}).length;
  const failures=rows.filter(r=>r.error||r.http_status>=400).length;
  const unchecked=rows.filter(r=>r.checked_at==null).length;
  target.append(overviewRow('Domain attention',due+' renewals due · '+failures+' last-check errors · '+unchecked+' unchecked'));
 }
 const g=window.googleOverview?.();
 target.append(overviewRow('Communications',!native?'Example data only':g?.connected?g.unread+' unread in loaded sample · '+g.events+' loaded events':'Google session not connected'));
 const mapped=projects.filter(p=>p.lovable_url);
 target.append(overviewRow('Lovable',mapped.length+' mapped project records · no workspace sync'));
 const list=$('lovableList');list.replaceChildren();
 if(!mapped.length)list.append(el('div','empty','No Lovable project links saved. Map one from a project workspace.'));
 for(const p of mapped){
  const row=el('div','activity-item lovable-row',''),left=el('div','','');left.append(el('strong','',p.name),el('small','',[p.business,p.domain,p.lovable_url].filter(Boolean).join(' · ')));
  const detail=el('button','secondary','Details');detail.onclick=()=>window.openProject(p.id);
  const open=el('button','primary','Open Lovable');open.disabled=!native||busy;open.onclick=()=>openLink(p.id,'lovable');
  const actions=el('div','actions','');actions.append(detail,open);row.append(left,actions);list.append(row);
 }
 $('refreshOverview').disabled=busy;
 refreshOpenButtons();
}
function openLink(id,kind){if(!native||busy)return;run(async()=>{await invoke('open_project_link',{id,kind});message('Link opened in your system browser.');});}
window.renderOverview=renderOverview;
window.loadOverview=()=>{if(native)run(async()=>{overviewDomains=await invoke('list_domains');});else renderOverview();};
$('refreshOverview').onclick=window.loadOverview;
$('openAlerts').onclick=()=>page('Alerts');
$('mapLovable').onclick=()=>page('Projects');
document.querySelectorAll('[data-open]').forEach(b=>b.onclick=()=>{if(selectedProject!==null)openLink(selectedProject,b.dataset.open);});
const oldOpen=window.openProject;
window.openProject=id=>{oldOpen(id);refreshOpenButtons();};
render();
if(native){setTimeout(()=>{if(!busy)window.loadOverview();},1000);}
