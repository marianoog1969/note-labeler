
(function(){var v=new URLSearchParams(location.search).get("v");if(v)document.querySelectorAll(".appver").forEach(function(e){e.textContent=v;});})();
(function(){
  var q=document.getElementById('q'),qx=document.getElementById('qx'),qi=document.getElementById('qi'),qn=document.getElementById('qn');
  var box=q.parentNode,main=document.querySelector('main'),secs=[].slice.call(main.querySelectorAll('section')),
      links=[].slice.call(document.querySelectorAll('nav li')),hits=[],cur=-1,t;
  function norm(x){return x.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();}
  function clear(){
    [].slice.call(main.querySelectorAll('mark.hit')).forEach(function(m){var p=m.parentNode;p.replaceChild(document.createTextNode(m.textContent),m);p.normalize();});
    secs.forEach(function(s){s.classList.remove('hide');});links.forEach(function(l){l.classList.remove('dim');});
    hits=[];cur=-1;qi.textContent='';qn.classList.remove('on');
  }
  function mark(node,term){
    var w=document.createTreeWalker(node,NodeFilter.SHOW_TEXT,{acceptNode:function(n){
      var p=n.parentNode.nodeName;return (p==='SCRIPT'||p==='STYLE')?NodeFilter.FILTER_REJECT:NodeFilter.FILTER_ACCEPT;}}),list=[],n;
    while((n=w.nextNode()))list.push(n);
    list.forEach(function(n){
      var txt=n.nodeValue,nt=norm(txt);if(nt.length!==txt.length)return;
      var i=nt.indexOf(term);if(i<0)return;
      var frag=document.createDocumentFragment(),last=0;
      while(i>=0){
        frag.appendChild(document.createTextNode(txt.slice(last,i)));
        var m=document.createElement('mark');m.className='hit';m.textContent=txt.slice(i,i+term.length);frag.appendChild(m);
        last=i+term.length;i=nt.indexOf(term,last);
      }
      frag.appendChild(document.createTextNode(txt.slice(last)));n.parentNode.replaceChild(frag,n);
    });
  }
  function go(d){
    if(!hits.length)return;
    if(cur>=0)hits[cur].classList.remove('cur');
    cur=(cur+d+hits.length)%hits.length;hits[cur].classList.add('cur');
    hits[cur].scrollIntoView({block:'center',behavior:'smooth'});
    qi.textContent=(cur+1)+' %OF% '+hits.length+' %RES%';
  }
  function run(){
    clear();var raw=q.value.trim();box.classList.toggle('has',!!q.value);
    if(raw.length<2)return;
    var term=norm(raw);
    secs.forEach(function(s,i){
      if(norm(s.textContent).indexOf(term)<0){s.classList.add('hide');if(links[i])links[i].classList.add('dim');}
      else mark(s,term);
    });
    hits=[].slice.call(main.querySelectorAll('mark.hit'));
    if(!hits.length){qi.textContent='%NONE%';return;}
    qn.classList.add('on');go(1);
  }
  q.addEventListener('input',function(){clearTimeout(t);t=setTimeout(run,150);});
  q.addEventListener('keydown',function(e){if(e.key==='Enter'){e.preventDefault();go(e.shiftKey?-1:1);}});
  qx.addEventListener('click',function(){q.value='';run();q.focus();});
  document.getElementById('qp').addEventListener('click',function(){go(-1);});
  document.getElementById('qnx').addEventListener('click',function(){go(1);});
  document.addEventListener('keydown',function(e){
    var tag=(e.target.tagName||'');
    if(e.key==='/'&&tag!=='INPUT'){e.preventDefault();q.focus();q.select();}
    else if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'){e.preventDefault();q.focus();q.select();}
    else if(e.key==='Escape'&&document.activeElement===q){q.value='';run();q.blur();}
  });
})();
