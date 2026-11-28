'use strict';
let selectedProject=null;
window.groupSelection='';
window.renderGroups=()=>{
  const target=$('groupFilter');target.replaceChildren();
  const groups=[...new Set(projects.map(p=>p.business||'Ungrouped'))].sort();
  if(window.groupSelection&&!groups.includes(window.groupSelection))window.groupSelection='';
  for(const [value,label] of [['','All groups'],...groups.map(g=>[g,g])]){
    const b=el('button','group-chip'+(window.groupSelection===value?' selected':''),label);b.type='button';b.onclick=()=>{window.groupSelection=value;render();};target.append(b);
  }
};
window.openProject=id=>{
  const p=projects.find(x=>x.id===id);if(!p)return;
  page('Projects');selectedProject=id;$('workspace').hidden=true;$('add').hidden=true;$('syncTop').hidden=true;
  $('detailPanel').hidden=false;$('title').textContent='Project workspace';$('crumb').textContent='Projects / Details';
  $('detailName').textContent=p.name;$('detailSource').textContent=p.repository_url||'Local project';
  $('business').value=p.business||'';$('domain').value=p.domain||'';$('lovableUrl').value=p.lovable_url||'';$('localFolder').value=p.local_folder||'';
  $('activity').replaceChildren();$('loadActivity').disabled=!native||!hasCredential||p.source!=='GitHub'||busy;
  window.renderOperations?.();
  $('detailNotice').textContent=native?'Mappings stay in SQLite. Live activity uses read-only GitHub requests.':'Preview mode: mappings are temporary; live GitHub activity is disabled.';
};
$('backProject').onclick=()=>{selectedProject=null;page('Projects');render();};
$('mappingForm').onsubmit=e=>{
  e.preventDefault();const id=selectedProject,p=projects.find(x=>x.id===id);if(!p)return;
  const fields={business:$('business').value.trim(),domain:$('domain').value.trim().toLowerCase(),lovableUrl:$('lovableUrl').value.trim(),localFolder:$('localFolder').value.trim()};
  if(fields.domain&&!/^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(fields.domain)){message('Enter a domain name without a scheme or path.',true);return;}
  if(fields.lovableUrl){try{const u=new URL(fields.lovableUrl);if(u.protocol!=='https:'||u.username||u.password||u.port)throw Error();}catch{message('Enter a valid HTTPS project URL.',true);return;}}
  run(async()=>{if(native){await invoke('save_metadata',{id,...fields});await refresh();}else{Object.assign(p,{business:fields.business,domain:fields.domain,lovable_url:fields.lovableUrl,local_folder:fields.localFolder});}
    render();message(native?'Project mapping saved locally.':'Temporary project mapping saved.');});
};
$('loadActivity').onclick=()=>{
  const id=selectedProject;if(!native||!hasCredential||busy||id===null)return;
  $('loadActivity').disabled=true;$('activity').replaceChildren();$('activity').append(el('p','','Loading read-only GitHub activity…'));
  run(async()=>{try{const sections=await invoke('github_detail',{id});if(selectedProject!==id||$('detailPanel').hidden)return;
    const target=$('activity');target.replaceChildren();
    for(const section of sections){const card=el('section','activity-card','');card.append(el('h3','',section.label));
      if(section.error)card.append(el('p','activity-error',section.error));
      else if(!section.items.length)card.append(el('p','','No records returned.'));
      else for(const item of section.items){const row=el('div','activity-item','');row.append(el('strong','',item.title||'Untitled'),el('small','',item.subtitle));card.append(row);}
      target.append(card);
    }
  }catch(e){$('activity').replaceChildren();throw e;}finally{$('loadActivity').disabled=false;}});
};
render();
