(() => {
  "use strict";
  const root=document.documentElement;
  const themes=JSON.parse(document.getElementById("themes").textContent);
  const shot=document.getElementById("shot");
  const buttons=[...document.querySelectorAll(".swatches button")];
  const paints=[...document.querySelectorAll(".paint")];
  const motion=matchMedia("(prefers-reduced-motion: no-preference)");
  const size=()=>document.querySelector(".sizes :checked").value;
  const narrow=matchMedia("(orientation:portrait) and (max-width:900px)");
  const crop=shot.previousElementSibling;
  const dense=matchMedia("(min-resolution:1.25dppx)");
  const source=(theme,n,tall)=> {
    const id=theme+(tall?"-crop-"+n:n==="50"?"-50":"");
    return window.SHOTS?.[id]??"shots/"+id+(dense.matches?"@2x":"")+".webp";
  };
  let active="ember-dark", version=0, raf=0, layers=[];
  const check=button=>buttons.forEach(b=>{
    b.tabIndex=button===b?0:-1;
    b.setAttribute("aria-checked",String(b===button));
  });
  const stop=()=>{
    cancelAnimationFrame(raf);
    for(const el of layers) el.remove();
    layers=[];
  };
  function apply(id){
    const {bar,text,kind,name}=themes[id];
    root.style.setProperty("--gallery",bar);
    root.style.setProperty("--fg",text);
    root.dataset.kind=kind;
    crop.srcset=source(id,size(),true);
    shot.removeAttribute("srcset");
    shot.src=source(id,size(),false);
    shot.alt="Bookshop sample in "+name+". Get cart with size "+size()+", query parameters, JSON response with status 200 and cURL command.";
    active=id;
    stop();
  }
  // Sample the outer contour of the brand. The new paper is cut at this edge.
  const profile=document.createElementNS("http://www.w3.org/2000/svg","path");
  profile.setAttribute("d",document.querySelector(".pen path").getAttribute("d").split(" C").slice(0,8).join(" C"));
  const length=profile.getTotalLength();
  const samples=Array.from({length:89},(_,i)=>{
    const pt=profile.getPointAtLength(length*i/88);
    return [(pt.x-3)/26,(pt.y-1.7)/28.3];
  });
  const ys=samples.map(a=>a[1]);
  const contour=samples.slice(ys.indexOf(Math.min(...ys)),ys.indexOf(Math.max(...ys))+1);
  contour.unshift([contour[0][0],-.05]);
  contour.push([contour[contour.length-1][0],1.05]);
  const spread=.31;
  const across=(p,x)=>p*(1+spread+.08)+spread*(x-1)-.04;
  // One brush edge for the whole page. Points are fractions of the area it crosses.
  window.brush={
    points:p=>contour.map(([x,y])=>[across(p,x),y]),
    reach(x,y){
      let k=contour.findIndex(point=>point[1]>=y);
      if(k<1)k=k<0?contour.length-1:1;
      const [ax,ay]=contour[k-1],[bx,by]=contour[k];
      const at=ax+(bx-ax)*Math.min(1,Math.max(0,(y-ay)/(by-ay||1)));
      return (x+.04-spread*(at-1))/(1+spread+.08);
    }
  };
  function sweep(id,next,right) {
    if(!motion.matches || !CSS.supports("clip-path","polygon(0 0,100% 0,100% 100%)"))return apply(id);
    // Freeze the current composite until the newest choice has covered it.
    cancelAnimationFrame(raf);
    const {bar,text}=themes[id];
    const add=(parent,el,fill)=>{
      el.className="tint";
      el.setAttribute("aria-hidden","true");
      el.style.background=fill;
      el.style.clipPath="inset(100%)";
      parent.append(el);
      layers.push(el);
      return el;
    };
    const blades=paints.map(el=>add(el,document.createElement("div"),"#ff6c37"));
    const sheets=paints.map(el=>add(el,document.createElement("div"),bar));
    // Give the paint its own contrasting lettering. These mirrors never receive
    // focus or input, and disappear with the brush at the end of the stroke.
    for (const selector of [".demo",".themes"]) {
      const original=document.querySelector(selector);
      const host=original.parentElement;
      const surface=add(host,document.createElement("div"),"transparent");
      const copy=original.cloneNode(true);
      surface.inert=true;
      surface.style.setProperty("--fg",text);
      surface.classList.add("lettering");
      copy.querySelectorAll("[id],[name]").forEach(el=>{el.removeAttribute("id");el.removeAttribute("name");});
      copy.querySelectorAll("button,input").forEach(el=>el.tabIndex=-1);
      surface.append(copy);
      sheets.push(surface);
    }
    const figure=shot.closest("figure");
    blades.push(add(figure,document.createElement("div"),"#ff6c37"));
    sheets.push(add(figure,next,bar));
    let start;
    function wipe(now){
      start??=now;
      const t=Math.min(1,(now-start)/720);
      if(t===1){ apply(id); return; }
      const at=t*t*(3-2*t);
      // The curve belongs to the viewport, so it runs on from the window into the page.
      const cut=(els,p)=>{
        const points=brush.points(p).map(([x,y])=>[(right?1-x:x)*innerWidth,y*innerHeight]);
        const far=right?innerWidth+99:-99;
        points.unshift([far,-9999],[points[0][0],-9999]);
        points.push([points[points.length-1][0],9999],[far,9999]);
        for(const el of els){
          const box=el.parentElement.getBoundingClientRect();
          el.style.clipPath="polygon("+points.map(([x,y])=>(x-box.left).toFixed(1)+"px "+(y-box.top).toFixed(1)+"px").join(",")+")";
        }
      };
      cut(blades,at+.014);
      cut(sheets,at);

      raf=requestAnimationFrame(wipe);
    }
    raf=requestAnimationFrame(wipe);
  }
  function choose(button,instant=false){
    const id=button.dataset.theme;
    const ticket=++version;
    const url=source(id,size(),narrow.matches);
    check(button);
    const next=new Image();
    const rect=button.getBoundingClientRect();
    // Decode before the stroke, or its first frame waits for a nine megapixel image.
    next.onload=()=>next.decode().catch(()=>{}).then(()=>{
      if(ticket!==version)return;
      if(instant || layers.length>=42 || (id===active&&!layers.length))apply(id);
      else sweep(id,next,rect.x+rect.width/2>innerWidth/2);
    });
    next.onerror=()=>{if(ticket===version){check(buttons.find(b=>b.dataset.theme===active));stop();}};
    next.src=url;
    if(instant && next.complete && next.naturalWidth)apply(id);
  }
  buttons.forEach((button,at)=>{
    button.addEventListener("click",()=>choose(button));
    button.addEventListener("keydown",event=>{
      const count=buttons.length;
      const index={ArrowRight:at+1,ArrowDown:at+1,ArrowLeft:at-1,ArrowUp:at-1,Home:0,End:count-1}[event.key];
      if(index===undefined)return;
      event.preventDefault();
      const target=buttons[(index+count)%count];
      target.focus();
      choose(target);
    });
  });
  // Fetch the other captures once the reader starts scrolling, so the first brush stroke never waits.
  const warmed=new Map();
  function warm(){
    if(window.SHOTS || navigator.connection?.saveData)return;
    const other=size()==="20"?"50":"20";
    for(const [id,n] of [[active,other],...buttons.map(b=>[b.dataset.theme,size()])]){
      const url=source(id,n,narrow.matches);
      if(warmed.has(url))continue;
      const image=new Image();
      image.fetchPriority="low";
      image.src=url;
      warmed.set(url,image);
    }
  }
  window.addEventListener("scroll",warm,{passive:true,once:true});
  document.querySelector(".sizes").addEventListener("change",warm);
  const sync=()=>choose(buttons.find(b=>b.tabIndex===0),true);
  document.querySelector(".sizes").addEventListener("change",sync);
  motion.addEventListener("change",sync);
  document.addEventListener("visibilitychange",()=>{if(document.hidden&&layers.length)sync();});
  if(size()!=="20")sync();
  // Derive each frame solely from scroll position. No momentum or scroll capture.
  const by = selector=>document.querySelector(selector);

  const diff=by(".code .del"), added=by(".code .add"), list=by(".spec dl"), tail=by(".return");
  const clamp = n=>Math.max(0,Math.min(1,n));
  const smooth = v=>v*v*(3-2*v);
  let scheduled = false;
  function paint() {
    scheduled=false;
    if (!motion.matches) {
      for (const el of [diff,added,list,tail]) el.removeAttribute("style");
      return;
    }
    const h=innerHeight;

    const line=diff.getBoundingClientRect().top;
    const features=list.getBoundingClientRect();
    const bottom=tail.parentElement.getBoundingClientRect().top;
    const enter = (y,a,b)=>smooth(clamp((a-y/h)/(a-b)));
    const amount=innerWidth<680 ? .45 : 1;

    diff.style.setProperty("--wash",enter(line,.95,.60));
    added.style.setProperty("--wash",enter(line,.86,.50));
    list.style.setProperty("--read",clamp((.51*h-features.top)/features.height));
    tail.style.transform="translateY(calc(-50% + "+(58*amount*(1-enter(bottom,1,.38)))+"px))";
  }
  function queue() {
    if (!scheduled && window.requestAnimationFrame) {
      scheduled=true;
      requestAnimationFrame(paint);
    }
  }
  window.addEventListener("scroll",queue,{passive:true});
  window.addEventListener("resize",queue);
  window.addEventListener("pageshow",queue);
  document.addEventListener("visibilitychange",queue);
  motion.addEventListener?.("change",queue);
  document.fonts?.ready.then(queue);
  queue();
  for(const button of document.querySelectorAll(".line button")){
    const code=button.previousElementSibling;
    // A long command scrolls sideways on a phone, so the keyboard must be able to reach it.
    code.tabIndex=0;
    let timer;
    button.addEventListener("click",async()=>{
      let done=true;
      try{ await navigator.clipboard.writeText(code.textContent); }
      catch{ getSelection().selectAllChildren(code); done=false; }
      button.textContent=done?"Copied":"Selected";
      clearTimeout(timer);
      timer=setTimeout(()=>{ button.textContent="Copy"; },1600);
    });
  }
})();
