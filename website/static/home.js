// The home page: the small editor that visitors can type in, and the feature tour.
{
const $=i=>document.getElementById(i),src=$('src'),hl=$('hl'),pv=$('pv'),esc=s=>s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;');
const inl=s=>esc(s).replace(/`([^`]+)`/g,'<code>$1</code>').replace(/\*\*([^*]+)\*\*/g,'<strong>$1</strong>').replace(/\*([^*]+)\*/g,'<em>$1</em>').replace(/~~([^~]+)~~/g,'<del>$1</del>').replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g,'<a href="$2" rel="nofollow">$1</a>');
const cells=l=>l.trim().replace(/^\||\|$/g,'').split('|').map(c=>c.trim());
function md(t){let L=t.split('\n'),o='',i=0,m;while(i<L.length){const l=L[i];
if(m=l.match(/^(#{1,6})\s+(.*)/)){const n=Math.min(m[1].length,3);o+=`<h${n}>${inl(m[2])}</h${n}>`;i++}
else if(/^\s*[-*]\s/.test(l)){o+='<ul>';while(i<L.length&&(m=L[i].match(/^\s*[-*]\s+(?:\[([ xX])\]\s+)?(.*)/))){o+=m[1]===undefined?`<li>${inl(m[2])}</li>`:`<li class="t${m[1]!==' '?' on':''}">${inl(m[2])}</li>`;i++}o+='</ul>'}
else if(l.trim()[0]==='|'&&/^\s*\|?[\s:|-]+$/.test(L[i+1]||'')&&(L[i+1]||'').includes('-')){o+='<table><tr>'+cells(l).map(c=>`<th>${inl(c)}</th>`).join('')+'</tr>';i+=2;while(i<L.length&&L[i].trim()[0]==='|'){o+='<tr>'+cells(L[i]).map(c=>`<td>${inl(c)}</td>`).join('')+'</tr>';i++}o+='</table>'}
else if(m=l.match(/^>\s?(.*)/)){o+=`<blockquote>${inl(m[1])}</blockquote>`;i++}
else if(!l.trim())i++;
else{const p=[l];i++;while(i<L.length&&L[i].trim()&&!/^(#{1,6}\s|\s*[-*]\s|>|\s*\|)/.test(L[i]))p.push(L[i++]);o+=`<p>${inl(p.join(' '))}</p>`}}return o}
const draw=()=>{hl.innerHTML=src.value.split('\n').map(l=>/^#{1,6}\s/.test(l)?`<span class="h">${esc(l)}</span>`:esc(l)).join('\n')+'\n';pv.innerHTML=md(src.value);hl.scrollTop=src.scrollTop};
src.addEventListener('input',draw);src.addEventListener('scroll',()=>{hl.scrollTop=src.scrollTop;const r=src.scrollHeight-src.clientHeight;if(r>0)pv.scrollTop=src.scrollTop/r*(pv.scrollHeight-pv.clientHeight)});draw();
for(const b of document.querySelectorAll('[data-w]'))b.addEventListener('click',()=>{const w=b.dataset.w,a=src.selectionStart,z=src.selectionEnd,s=src.value.slice(a,z)||'text';src.setRangeText(w+s+w,a,z);src.focus();src.setSelectionRange(a+w.length,a+w.length+s.length);draw()});
const F=[['Live preview','The page updates while you type, tables and task lists included.','02-live-preview'],['Folders','Browse and open your notes in the sidebar.','01-files-and-folders'],['Find and replace','With match case, whole word and regular expressions.','11-replace-with-regex'],['Your layout','Editor, preview or both, and a sidebar you can resize or hide.','09-views-and-sidebar'],['Spell check','Suggestions on a right-click, and your own dictionary.','12-spell-check'],['Export to DOCX','In A4 or US Letter, ready for Word.','15-export-docx']];
const tabs=$('tabs'),shot=$('shot');tabs.innerHTML=F.map((f,i)=>`<button role="tab" id="t${i}" aria-controls="panel"><b>${f[0]}</b><span>${f[1]}</span></button>`).join('');
const B=[...tabs.children],pick=i=>{B.forEach((b,j)=>{b.setAttribute('aria-selected',i===j);b.tabIndex=i===j?0:-1});shot.src=`/gifs/${F[i][2]}.gif`;shot.alt=F[i][0]+': '+F[i][1];$('panel').setAttribute('aria-labelledby','t'+i)};
B.forEach((b,i)=>{b.addEventListener('click',()=>pick(i));b.addEventListener('keydown',e=>{const d={ArrowDown:1,ArrowUp:-1}[e.key];if(d){e.preventDefault();const n=(i+d+B.length)%B.length;pick(n);B[n].focus()}})});pick(0);
}
