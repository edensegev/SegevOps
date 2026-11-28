'use strict';
let domainRows=[];
const previewRenewals=new Map();
const fmt=seconds=>seconds==null?'—':new Date(seconds*1000).toLocaleDateString();
function renewalLabel(date){
 if(!date)return 'Not entered';
 const [y,m,d]=date.split('-').map(Number), now=new Date();
 const delta=Math.round((Date.UTC(y,m-1,d)-Date.UTC(now.getFullYear(),now.getMonth(),now.getDate()))/86400000);
 return delta<0?'Overdue by '+(-delta)+' days':delta===0?'Due today':'Due in '+delta+' days';
}
function domainsPreview(){
 const grouped=new Map();
 for(const p of projects.filter(p=>p.domain)){const names=grouped.get(p.domain)||[];names.push(p.name);grouped.set(p.domain,names);}
 return [...grouped].map(([domain,names])=>({domain,projects:names.join(', '),renewal_date:previewRenewals.get(domain)||''}));
}
function renderDomains(){
 const target=$('domainList');target.replaceChildren();
 const rows=native?domainRows:domainsPreview();
 if(!rows.length){target.append(el('div','empty','Map a website domain in a project workspace to get started.'));return;}
 for(const row of rows){
   const card=el('section','domain-card',''),top=el('div','domain-top',''),info=el('div','','');
   info.append(el('h3','',row.domain),el('p','',row.projects));
   const status=row.error?'Check failed':row.http_status!=null?'HTTP '+row.http_status:'Not checked';
   top.append(info,el('span','state',status));card.append(top);
   const facts=el('div','domain-facts','');
   for(const [label,value] of [['Last check',fmt(row.checked_at)],['Response time',row.latency_ms==null?'—':row.latency_ms+' ms'],['TLS certificate expiry',fmt(row.cert_expiry)],['Renewal',renewalLabel(row.renewal_date)]]){
      const fact=el('div','','');fact.append(el('small','',label),el('strong','',value));facts.append(fact);
   }
   card.append(facts);if(row.error)card.append(el('p','activity-error',row.error));
   const form=el('form','domain-actions',''),label=el('label','','Renewal date'),input=el('input','','');input.type='date';input.value=row.renewal_date||'';input.setAttribute('aria-label','Renewal date for '+row.domain);label.append(input);
   const save=el('button','secondary','Save date');save.type='submit';save.disabled=busy;
   const check=el('button','primary','Check HTTPS');check.type='button';check.disabled=!native||busy;
   form.append(label,save,check);card.append(form);target.append(card);
   form.onsubmit=e=>{e.preventDefault();const date=input.value;run(async()=>{if(native){await invoke('save_renewal',{domain:row.domain,date});domainRows=await invoke('list_domains');}else previewRenewals.set(row.domain,date);message(native?'Renewal date saved locally.':'Temporary renewal date saved.');});};
   check.onclick=()=>run(async()=>{await invoke('check_domain',{domain:row.domain});domainRows=await invoke('list_domains');message('Website check recorded. Review the result below.');});
 }
}
window.loadDomains=()=>{if(native)run(async()=>{domainRows=await invoke('list_domains');});else renderDomains();};
window.renderOperations=()=>{
 $('domainCount').textContent=new Set(projects.map(p=>p.domain).filter(Boolean)).size;
 if(!$('domainsPanel').hidden)renderDomains();
 const p=projects.find(x=>x.id===selectedProject);
 document.querySelectorAll('[data-launch]').forEach(b=>b.disabled=!native||busy||!p?.local_folder);
 $('reloadDomains').disabled=busy;
};
$('reloadDomains').onclick=window.loadDomains;
document.querySelectorAll('[data-launch]').forEach(b=>b.onclick=()=>{
 if(!native||busy||selectedProject==null)return;
 const p=projects.find(x=>x.id===selectedProject);
 if(!p?.local_folder)return;
 if(b.dataset.launch==='claude'&&!confirm('Launch Claude Code in the saved project folder? Claude may use your existing account and incur usage charges.'))return;
 run(async()=>{await invoke('launch_project',{id:p.id,tool:b.dataset.launch});message('Launch request sent to Windows.');});
});
render();
