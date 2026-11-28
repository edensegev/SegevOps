'use strict';
let googleConnected=false,mailRows=[],eventRows=[],alertRows=[];
const demoMail=[{subject:'Example business – website review',sender:'demo@example.com',date:'Sample message',unread:true},{subject:'Studio – project update',sender:'studio@example.org',date:'Sample message',unread:false}];
const demoEvents=[{title:'Example business planning',start:'Illustrative event'},{title:'Studio review',start:'Illustrative event'}];
function commMatch(text){return text.toLowerCase().includes($('commSearch').value.trim().toLowerCase());}
function renderComms(){
 $('googleStatus').textContent=!native?'Preview only':googleConnected?'Session connected':'Not connected';
 for(const id of ['googleId','googleSecret','googleConnect'])$(id).disabled=!native||busy;
 for(const id of ['googleDisconnect','googleRefresh'])$(id).disabled=!native||busy||!googleConnected;
 const m=$('mailList'),e=$('eventList');m.replaceChildren();e.replaceChildren();
 for(const item of (native?mailRows:demoMail).filter(x=>commMatch(x.subject+' '+x.sender))){const row=el('div','activity-item','');row.append(el('strong','',(item.unread?'● ':'')+(item.subject||'(No subject)')),el('small','',item.sender),el('small','',item.date));m.append(row);}
 for(const item of (native?eventRows:demoEvents).filter(x=>commMatch(x.title))){const row=el('div','activity-item','');row.append(el('strong','',item.title),el('small','',item.start));e.append(row);}
 if(!m.children.length)m.append(el('p','','No matching messages loaded.'));
 if(!e.children.length)e.append(el('p','','No matching events loaded.'));
 if(!$('alertsPanel').hidden)renderAlerts();
}
window.renderComms=renderComms;
window.googleSessionStatus=()=>googleConnected?'Session connected':'Setup required';
window.googleOverview=()=>({connected:googleConnected,mail:mailRows.length,unread:mailRows.filter(m=>m.unread).length,events:eventRows.length});
window.loadCommsStatus=()=>{if(native)run(async()=>{googleConnected=await invoke('google_status');if(!googleConnected){mailRows=[];eventRows=[];}});else renderComms();};
$('commSearch').oninput=renderComms;
$('googleForm').onsubmit=e=>{e.preventDefault();if(!native||busy)return;const clientId=$('googleId').value.trim(),clientSecret=$('googleSecret').value;$('googleSecret').value='';if(!clientId||!clientSecret){message('Enter your desktop OAuth client ID and secret.',true);return;}
 run(async()=>{message('Complete Google sign-in in your system browser.');await invoke('google_connect',{clientId,clientSecret});googleConnected=await invoke('google_status');mailRows=[];eventRows=[];message('Google session connected. Refresh communications to load data.');});};
$('googleDisconnect').onclick=()=>{if(native)run(async()=>{await invoke('google_disconnect');googleConnected=false;mailRows=[];eventRows=[];message('Local session cleared. Revoke access in Google Account settings if needed.');});};
$('googleRefresh').onclick=()=>{if(native)run(async()=>{googleConnected=await invoke('google_status');if(!googleConnected){mailRows=[];eventRows=[];throw 'Session expired. Sign in again.';}const [mail,events]=await Promise.allSettled([invoke('google_mail'),invoke('google_calendar')]);mailRows=mail.status==='fulfilled'?mail.value:[];eventRows=events.status==='fulfilled'?events.value:[];const errors=[mail,events].filter(x=>x.status==='rejected').map(x=>String(x.reason));message(errors.length?'Some data could not be loaded: '+errors.join(' · '):'Communications refreshed.',errors.length>0);});};
function daysTo(date){if(!date)return null;const [y,m,d]=date.split('-').map(Number),n=new Date();return Math.round((Date.UTC(y,m-1,d)-Date.UTC(n.getFullYear(),n.getMonth(),n.getDate()))/86400000);}
function renderAlerts(){
 const target=$('alertList');target.replaceChildren();let count=0;
 function add(title,detail){count++;const row=el('div','activity-item','');row.append(el('strong','activity-error',title),el('small','',detail));target.append(row);}
 for(const r of (native?alertRows:domainsPreview())){const d=daysTo(r.renewal_date);if(d!==null&&d<=30)add(r.domain+' · renewal',renewalLabel(r.renewal_date));if(r.error)add(r.domain+' · last HTTPS check failed',r.error);else if(r.http_status>=400)add(r.domain+' · HTTP '+r.http_status,'Most recent check');if(r.cert_expiry!=null&&r.cert_expiry*1000-Date.now()<=30*86400000)add(r.domain+' · TLS expiry',fmt(r.cert_expiry));}
 if(!count)target.append(el('div','empty','No alerts from available records. Unchecked domains are not verified healthy.'));
}
window.loadAlerts=()=>{if(native)run(async()=>{alertRows=await invoke('list_domains');});else renderAlerts();};
$('reloadAlerts').onclick=window.loadAlerts;
render();

// Refresh only local session validity; do not fetch mail or calendar in the background.
if(native)setInterval(async()=>{if(busy||!googleConnected)return;try{if(!await invoke('google_status')){googleConnected=false;mailRows=[];eventRows=[];render();}}catch{/* Keep current status on IPC failure. */}},30000);
