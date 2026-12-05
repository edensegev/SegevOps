'use strict';
const $=id=>document.getElementById(id);
const invoke=window.__TAURI__?.core?.invoke;
const native=typeof invoke==='function';
let projects=[], hasCredential=false, busy=false;
const demo=[{id:1,name:'Example App',domain:'example.com',business:'Example business',source:'Local',status:'Planning',repository_url:null},{id:2,name:'Studio Portal',domain:'example.org',business:'Studio',source:'Local',status:'Planning',repository_url:null}];
const sources=[['GitHub','GH'],['Lovable','LV'],['Domains','DN'],['Email','@'],['Cloud','CL'],['AI services','AI']];
function el(tag,cls,text){const x=document.createElement(tag);x.className=cls;x.textContent=text;return x;}
function message(text,error=false){$('message').textContent=text;$('message').hidden=false;$('message').classList.toggle('error',error);}
function render(){
  $('total').textContent=projects.length;
  $('repoCount').textContent=projects.filter(p=>p.source==='GitHub').length;
  $('credentialMetric').textContent=hasCredential?'Saved':'Not saved';
  $('credentialTag').textContent=hasCredential?'Credential saved':'Not saved';
  const list=$('projectList');list.replaceChildren();
  const q=$('search').value.trim().toLowerCase();
  for(const p of projects.filter(p=>(p.name+' '+(p.business||'')+' '+(p.domain||'')).toLowerCase().includes(q)&&(!window.groupSelection||(p.business||'Ungrouped')===window.groupSelection))){
    const row=el('div','project-row',''),info=el('div','project-info',''),txt=el('div','project-text','');
    txt.append(el('strong','',p.name),el('small','',[p.business,p.domain,p.repository_url].filter(Boolean).join(' · ')||'Local project'));
    info.append(el('div','avatar',p.name.slice(0,2).toUpperCase()),txt);
    const detail=el('button','link detail-link','Details →');detail.type='button';detail.onclick=()=>window.openProject?.(p.id);row.append(info,el('span','source',p.source),el('span','state',p.status),detail);list.append(row);
  }
  if(!list.children.length){const empty=el('div','empty','');empty.append(el('b','','No projects to display'),el('span','','Add a local project or import repositories from GitHub.'));list.append(empty);}
  const connections=$('connections');connections.replaceChildren();
  for(const [name,icon] of sources){const row=el('div','connection','');row.append(el('span','icon',icon),el('strong','',name),el('small','',name==='GitHub'?(hasCredential?'Credential saved':'Setup required'):(name==='Domains'?'On-demand checks':name==='Lovable'?'Manual mapping':name==='Email'?(window.googleSessionStatus?.()||'Setup required'):'Planned')));connections.append(row);}
  for(const id of ['sync','syncTop'])$(id).disabled=!native||!hasCredential||busy;
  $('disconnect').disabled=!native||!hasCredential||busy;
  $('saveToken').disabled=!native||busy;$('token').disabled=!native||busy;
  $('add').disabled=busy;
  window.renderGroups?.();
  window.renderOperations?.();
  window.renderComms?.();
  window.renderOverview?.();
  window.renderBusiness?.();
  window.renderFleet?.();
}
function page(name){
  $('detailPanel').hidden=true;
  $('domainsPanel').hidden=name!=='Domains';
  $('lovablePanel').hidden=name!=='Lovable';
  $('performancePanel').hidden=name!=='Performance';
  $('communicationsPanel').hidden=name!=='Communications';$('alertsPanel').hidden=name!=='Alerts';
  document.querySelectorAll('.nav').forEach(x=>x.classList.toggle('active',x.dataset.page===name));
  $('crumb').textContent=name;$('title').textContent={Dashboard:'Command centre',Projects:'Project portfolio',Integrations:'Service connections',Settings:'Settings',Domains:'Domain management',Communications:'Communications',Alerts:'Attention centre',Lovable:'Lovable projects',Performance:'Business performance'}[name];
  $('subtitle').textContent={Dashboard:'Projects, connections and operations in one place.',Projects:'Manage local projects and repository imports.',Integrations:'Configure read-only access to your services.',Settings:'Manage local storage and privacy.',Domains:'Monitor websites and track renewal dates.',Communications:'Read-only email and calendar overview.',Alerts:'Review local operational warnings.',Lovable:'Manage mapped project URLs and websites.',Performance:'Users, revenue and website traffic by project.'}[name];
  $('overview').hidden=name!=='Dashboard';$('fleetPanel').hidden=name!=='Dashboard';$('workspace').hidden=!['Dashboard','Projects'].includes(name);$('right').hidden=name!=='Dashboard';$('workspace').classList.toggle('single',name==='Projects');
  $('integrationPanel').hidden=name!=='Integrations';$('settings').hidden=name!=='Settings';$('add').hidden=!['Dashboard','Projects'].includes(name);$('syncTop').hidden=!['Dashboard','Projects'].includes(name);$('message').hidden=true;
  if(name==='Domains')window.loadDomains?.();
  if(name==='Communications')window.loadCommsStatus?.();if(name==='Alerts')window.loadAlerts?.();
  if(name==='Dashboard'){window.loadFleet?.();}
  if(name==='Lovable')window.renderOverview?.();
  if(name==='Performance')window.loadBusiness?.();
}
async function refresh(){if(native){projects=await invoke('list_projects');hasCredential=await invoke('github_has_credential');}window.invalidateFleet?.();render();}
async function run(action){if(busy)return;busy=true;render();try{await action();}catch(e){message(typeof e==='string'?e:'Operation failed. Check the application logs.',true);}finally{busy=false;render();}}
async function sync(){await run(async()=>{const result=await invoke('github_sync');await refresh();message('Imported '+result.imported+' accessible repositories.'+(result.truncated?' Import reached the 1,000-record limit.':''));});}
document.querySelectorAll('.nav').forEach(x=>x.addEventListener('click',()=>page(x.dataset.page)));
$('manage').onclick=()=>page('Integrations');$('search').oninput=render;$('sync').onclick=sync;$('syncTop').onclick=sync;
$('credentialForm').onsubmit=e=>{e.preventDefault();if(!native)return;const token=$('token').value;$('token').value='';run(async()=>{await invoke('github_save_credential',{token});await refresh();message('Credential saved locally. Select Import repositories to verify access.');});};
$('disconnect').onclick=()=>{if(native&&confirm('Remove the saved GitHub credential? Cached records will remain.'))run(async()=>{await invoke('github_disconnect');await refresh();message('Credential removed.');});};
$('add').onclick=()=>{$('projectName').value='';$('dialog').showModal();};$('cancel').onclick=()=>$('dialog').close();
$('projectForm').onsubmit=e=>{e.preventDefault();const name=$('projectName').value.trim();if(!name||name.length>80)return;$('dialog').close();run(async()=>{if(native){await invoke('add_project',{name});await refresh();}else{projects.push({id:Date.now(),name,source:'Local',status:'Planning',repository_url:null});} $('search').value='';message(native?'Project saved locally.':'Project added to this temporary preview.');});};
if(native){$('mode').textContent='Windows desktop';$('modeDetail').textContent='Local SQLite storage';$('storage').textContent='LOCAL MODE';$('previewNotice').hidden=true;run(async()=>{await refresh();if(typeof loadFleet==='function')await loadFleet();});}else{projects=demo.map(p=>({...p}));render();}
