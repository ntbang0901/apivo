(() => {
  "use strict";
  const one = selector => document.querySelector(selector);
  const pin=one(".pin"), story=one(".story"), origin=one(".origin"), file=one(".file");
  const hero=one(".hero"), intro=one(".intro"), nav=one("nav");
  const view=one(".view"), figure=one(".view figure"), dock=one(".demo");
  const canvas=one("#film"), ctx=canvas.getContext("2d");
  const backdrop=one(".backdrop"), scrub=one(".scrub"), knob=one(".rail i");
  const controls=[...document.querySelectorAll("[data-view]")];
  const sizeValue=()=>one(".sizes :checked").value;
  const motion=matchMedia("(prefers-reduced-motion: no-preference) and (min-height:560px)");
  const enabled=()=>motion.matches && document.documentElement.classList.contains("enhanced");
  const clamp=x=>Math.min(1,Math.max(0,x));
  const mix=(a,b,p)=>a+(b-a)*p;
  const ease=(t,a,b)=>{ const x=clamp((t-a)/(b-a)); return x*x*(3-2*x); };

  // Walk both edges of the brand outline, from the left ends to the elbow.
  function edge(pathData) {
    const curve = document.createElementNS("http://www.w3.org/2000/svg", "path");
    curve.setAttribute("d", pathData);
    const length = curve.getTotalLength();
    const points = Array.from({length: 161}, (_, i) => curve.getPointAtLength(i / 160 * length));
    return u => {
      const s = Math.max(0, Math.min(160, u * 160));
      const i = Math.min(159, Math.floor(s));
      return [mix(points[i].x, points[i+1].x, s-i), mix(points[i].y, points[i+1].y, s-i)];
    };
  }

  function outline() {
    const d = one(".pen path").getAttribute("d").replace("Z","").split(" C");
    const end = n => d[n].split(" ").slice(-2).join(" ");
    return [
      [edge(d.slice(0,4).join(" C")), edge("M"+end(9)+" C"+d.slice(10).join(" C"))],
      [edge("M"+end(3)+" C"+d.slice(4,8).join(" C")), edge("M"+end(7)+" C"+d.slice(8,10).join(" C"))]
    ].map(([outside, inside], lower) => (u,v) => {
      const a = outside(lower ? 1-u : u), b = inside(lower ? u : 1-u);
      return [mix(a[0],b[0],v),mix(a[1],b[1],v)];
    });
  }

  // The shot is a capture of a 1334 by 760 window. Coordinates are text bounds
  // in that logical space, including the variable on line 4 of the cURL pane.
  const wideTargets = [
    null, ["Get cart",368,87,48], ["GET",303,128,24], ["{{shopUrl}}/api/cart",411,128,115],
    ["params",356,163,42], ["page",342,246,28], ["{{page}}",557,246,46],
    ["size",342,271,22], ["20",557,271,14], null, ["bearer",1220,238,45], null,
    ["{{customerToken}}",1076,256,126]
  ];
  // The same bounds in the 408 by 656 crop that narrow screens show.
  const tallTargets = [
    null, ["Get cart",89.5,21.5,47], ["GET",19,59.5,24], ["{{shopUrl}}/api/cart",74,59.5,115],
    ["params",73,95,41], ["page",49,177.5,28], ["{{page}}",133.5,177.5,45.5],
    ["size",49,202.5,22], ["20",133.5,202.5,14], null, ["bearer",236.5,613.5,44], null,
    ["{{customerToken}}",81.5,631.5,125]
  ];
  // Where each value stands while the white fills the view: [column, row].
  const widePoster = [null,[1,0],[0,1],[1,1],[0,2],[0,3],[1,3],[0,4],[1,4],null,[0,5],null,[1,5]];
  const tallPoster = [null,[0,0],[0,1],[0,2],[0,3],[0,4],[1,4],[0,5],[1,5],null,[0,6],null,[0,7]];
  const groups=[[0,1],[2,3],[4,5,6],[7,8],[9,10,11],[12]];
  let data, shape;
  function measure() {
    shape ||= outline();
    const pt=pin.getBoundingClientRect();
    const el=origin.getBoundingClientRect(), box=figure.getBoundingClientRect();
    const w=pt.width, h=pt.height, dpr=devicePixelRatio || 1;
    const dest={x:box.left-pt.left,y:box.top-pt.top,w:box.width,h:box.height};
    const home={x:el.left-pt.left+el.width/2, y:el.top-pt.top+el.height/2, size:Math.min(el.width*1.06,el.height*1.035)};
    const tall=dest.h>dest.w, frameWidth=tall?408:1334;
    const targets=tall?tallTargets:wideTargets;
    const spans=[...document.querySelectorAll(".file code>span")];
    const rows=spans.map(s=>s.textContent.trim());
    const lines=[];
    const current=new DOMMatrix(getComputedStyle(file).transform);
    const adjustX=current.e+file.getBoundingClientRect().width/2;
    const adjustY=current.f+file.getBoundingClientRect().height/2;
    targets[8][0]=sizeValue();
    groups.forEach((group,n)=>{
      const lower=n>2?1:0;
      const lane=lower?5-n:n;
      const depth=(lane+.5)/3;
      const length=group.reduce((m,i)=>m+rows[i].length+2,0)-2;
      let off=0;
      for(const i of group){
        const row=rows[i], rect=spans[i].getBoundingClientRect();
        const css=getComputedStyle(spans[i]);
        const cell=(rect.width-parseFloat(css.paddingLeft))/spans[i].textContent.length;
        const font=parseFloat(css.fontSize);
        const left=rect.right-pt.left-cell*row.length-adjustX, cy=rect.top-pt.top+rect.height/2-adjustY;
        const [value,tx,ty,tw]=targets[i]||["",0,0,0];
        const start=value?row.lastIndexOf(value):-1;
        const glyphs=[];
        const project=q=>(lower?.12:.173)+(lower?.78:.733)*q;
        for(let j=0;j<row.length;j++){
          if(row[j]===" ")continue;
          const f=(off+j+.5)/length;
          const u=project(f);
          const [x,y]=shape[lower](u,depth), [px,py]=shape[lower](u+.002,depth);
          const keep=start>=0 && j>=start && j<start+value.length;
          glyphs.push({
            c:row[j], f, j, keep, x:x-16, y:y-16, tilt:Math.atan2(py-y,px-x),
            em:Math.min(lower?.042:.030,Math.hypot(px-x,py-y)*.735/.002/32/length*1.42),
            tx:dest.x+(tx+(j-start+.5)*tw/Math.max(value.length,1))*dest.w/frameWidth,
            ty:dest.y+ty*dest.w/frameWidth, tf:Math.min(13,tw/Math.max(value.length,1)*1.5)*dest.w/frameWidth
          });
        }
        const ribbon=[];
        for(let k=0;k<=44;k++){
          const t=k/44;
          const u=mix(off===0?0:project((off-1)/length),
            off+row.length===length?1:project((off+row.length+1)/length),t);
          const edges=[];
          for(const sign of [-1,1]){
            const [x,y]=shape[lower](u,depth+sign*(lower?-1:1)*.158);
            edges.push([x-16,y-16]);
          }
          // Align the flat and curved span at each glyph. The brush tip
          // extends beyond the first character only in the curved state.
          const lo=project((off-.85)/length),hi=project((off+row.length+.85)/length);
          ribbon.push({t:clamp((u-lo)/(hi-lo)),edges});
        }
        lines.push({i,n,cell,cy,left,font,glyphs,ribbon,length,start,count:row.length,off});
        off+=row.length+2;
      }
    });
    const perimeter=[];
    for(const [lower,inside] of [[0,0],[1,0],[1,1],[0,1]]) {
      for(let k=0;k<=112;k++){
        const [x,y]=shape[lower](lower===inside?k/112:1-k/112,inside);
        perimeter.push([x-16,y-16]);
      }
    }
    return {dest,w,h,dpr,home,lines,perimeter,fileHeight:file.offsetHeight,travel:story.offsetHeight-h};
  }

  let position=0, manual=false, introFrame=0, scheduled=0, autoplayTimer=0;
  const introEnd=.32;
  // Spend more travel on opening the window. Continuous slope at both ends.
  const scene=p=>{
    const u=clamp(p/.88);
    return introEnd+(1-introEnd)*(u+.43*u*(1-u));
  };
  // The white covers everything from here until the brush edge uncovers the app.
  const covered=.77, wipeFrom=.80, wipeTo=.985;
  // Middle of the ribbon at its elbow, in brand units from the centre of the mark.
  const elbow=[9.9,-1.4];
  const active=()=>position>0 && position<1;
  function draw(t) {
    data ||= measure();
    const {dest,w,h,dpr,home,lines,perimeter}=data;
    const portrait=h>w;
    position=t;
    const exit=manual?1:ease(t,.32,.49);
    const centre=manual?1:ease(t,.33,.558);
    const close=ease(t,.485,.685);
    const fromFile=1-ease(t,.036,.138);
    const shown=t>=covered;
    const side=manual?Math.min(w*.70,h*.70):Math.min(w*.92,h*.99);
    const large=manual?Math.min(w*.80,h*.74):portrait?Math.max(w*2.4,h*1.5):Math.max(w*1.25,h*1.85);
    const scale0=mix(mix(home.size,side,centre),large,close)/32;
    const cx0=mix(home.x,w/2,centre)-(manual?0:close)*large*(portrait?.235:.105);
    const mid=Math.min(dest.y+dest.h/2, dest.y+dest.h+5-data.fileHeight/2);
    const cy0=mix(home.y,manual?mix(mid,dest.y+dest.h/2,ease(t,.35,.645)):h/2,centre);
    // Keep flying into the ribbon until no outline is left on screen.
    const frame=manual?dest:{x:0,y:0,w,h};
    const dive=ease(t,.63,covered+.02);
    const scale=scale0*Math.pow(Math.max(frame.w,frame.h)/4.3/scale0,dive);
    const pan=ease(t,.63,.735);
    const cx=mix(cx0+elbow[0]*scale0,frame.x+frame.w/2,pan)-elbow[0]*scale;
    const cy=mix(cy0+elbow[1]*scale0,frame.y+frame.h/2,pan)-elbow[1]*scale;
    const fileDX=manual?w/2-home.x:0;
    const fileDY=manual?mid-home.y:0;
    hero.classList.toggle("away",exit>.96);
    nav.style.opacity=intro.style.opacity=1-exit;
    nav.style.transform="translateY("+(-90*exit)+"px)";
    intro.style.transform=portrait?"translateY("+(-.23*h*exit)+"px)":"translateX("+(-.26*w*exit)+"px)";
    file.style.transform="translate(calc(-50% + "+fileDX+"px),calc(-50% + "+fileDY+"px))";
    file.style.opacity=fromFile;
    file.setAttribute("aria-hidden",String(t>.62));
    view.setAttribute("aria-hidden",String(t<=.62));
    view.classList.toggle("visible",t>=.98);
    view.style.opacity=shown?1:0;
    backdrop.style.opacity=manual||shown?1:0;
    dock.style.opacity=manual||shown?1:0;
    dock.classList.toggle("available",manual||t>=wipeTo);
    knob.style.transform="translateX("+t*100+"%)";
    const v=Math.round(t*100);
    if (v!==+scrub.value) scrub.value=v;
    scrub.setAttribute("aria-valuetext",v===0?"YAML file":v===100?"apivo window":v<68?"apivo mark, "+v+"%":"Opening request, "+v+"%");
    controls.forEach((b,i)=>b.setAttribute("aria-pressed",String(i===t)));
    if (!active()) {
      canvas.style.opacity=0;
      return;
    }
    if(canvas.width!==Math.round(w*dpr)||canvas.height!==Math.round(h*dpr)){
      canvas.width=Math.round(w*dpr);
      canvas.height=Math.round(h*dpr);
    }
    canvas.style.opacity=1;
    ctx.setTransform(dpr,0,0,dpr,0,0);
    ctx.clearRect(0,0,w,h);
    ctx.save();
    if(manual && t>.62){
      ctx.beginPath();
      ctx.roundRect(dest.x,dest.y,dest.w,dest.h,parseFloat(getComputedStyle(figure).borderRadius));
      ctx.clip();
    }
    ctx.fillStyle="#fffaf5";
    const fusing=ease(t,.638,.675);
    if(fusing>0 && !shown){
      ctx.beginPath();
      for(const [x,y] of perimeter) ctx.lineTo(cx+scale*x,cy+scale*y);
      ctx.closePath();
      ctx.globalAlpha=fusing;
      ctx.fill();
    }
    // Beside the controls the page is dark, so the words need the white sooner.
    const flood=manual?ease(t,.65,.685):ease(t,.745,covered);
    if(flood>0){
      ctx.globalAlpha=flood;
      ctx.fillRect(frame.x,frame.y,frame.w,frame.h);
    }

    // Every YAML row carries its own piece of the white ribbon, including
    // while neighbouring rows are moving into different columns.
    for (const line of lines) {
      const {i,n,left,cy:y,cell,font,count,length,off}=line;
      const form=ease(t,.05,.17);
      const join=ease(t,.11,.208);
      const curve=ease(t,.13+.006*n,.275+.008*n);
      const rw=Math.min(home.size*.98,w*.86);
      const rx=cx0-rw*.5;
      const ry=cy0+(n-2.5)*home.size*.116;
      const thickness=mix(font*.66,Math.min(rw*.028,22),join);
      const spread=1-ease(t,.645,.675);
      if(spread>0){
        ctx.globalAlpha=ease(t,.004,.06);
        ctx.beginPath();
        for(const edge of [0,1]){
          const sign=edge?1:-1;
          for(let k=0;k<line.ribbon.length;k++){
            const sample=line.ribbon[edge?line.ribbon.length-1-k:k];
            const {t:u,edges}=sample;
            const [x0,y0]=edges[edge];
            const flatX=mix(left+fileDX-5+(cell*count+10)*u,rx+rw*(off-.85+(count+1.7)*u)/length,form);
            const flatY=mix(y+fileDY,ry,join)+sign*thickness;
            ctx.lineTo(mix(flatX,cx+x0*scale,curve),mix(flatY,cy+y0*scale,curve));
          }
        }
        ctx.closePath();
        ctx.fill();
      }
      line.path={rx,ry,rw,form,join,curve};
    }

    // Draw live vector glyphs at device resolution, even at maximum magnification.
    ctx.font="620 48px JetBrains, monospace";
    ctx.textBaseline="middle";
    ctx.textAlign="center";
    const upright=frame.h>frame.w;
    const poster=upright?tallPoster:widePoster;
    const type=Math.min(frame.w*(upright?.076:.049),frame.h*(upright?.05:.085)), leading=type*(upright?1.9:1.6);
    const margin=frame.x+(frame.w-(upright?12:16.5)*type)/2, top=frame.y+frame.h/2-(upright?3.5:2.5)*leading;
    for (const {i,cell,cy:y,left,font,glyphs,path,start} of lines) {
      const {rx,ry,rw,form,join,curve}=path;
      const [column,row]=poster[i]||[0,0];
      const move=ease(t,.655+row*.004,.758+row*.002);
      const first=glyphs.find(g=>g.keep);
      // Each value reaches its field just before the brush edge does.
      const end=first?wipeTime((first.tx-frame.x)/frame.w,(first.ty-frame.y)/frame.h)-.006:1;
      const land=ease(t,Math.max(.78,end-.088),end);
      // Two words cross the path of another one, so they pass above it.
      const arc=i===1?-6*type*move*(1-move):i===10?-1.9*type*Math.sqrt(land*(1-land)):0;
      for (const g of glyphs) {
        const flatX=mix(left+fileDX+(g.j+.5)*cell,rx+rw*g.f,form);
        const flatY=mix(y+fileDY,ry,join);
        // The words leave the ribbon while the camera dives, so they keep a readable size.
        let x=mix(flatX,cx0+scale0*g.x,curve), yy=mix(flatY,cy0+scale0*g.y,curve);
        let fs=mix(mix(font,Math.min(rw*.032,19),form),g.em*32*scale0,curve);
        if(g.keep){
          x=mix(mix(x,margin+type*(column*4.5+(g.j-start+.5)*.6),move),g.tx,land);
          yy=mix(mix(yy,top+row*leading,move),g.ty,land)+arc;
          fs=mix(mix(fs,type,move),g.tf,land);
        }
        const opacity=ease(t,0,.052)*(g.keep?1:1-ease(t,.645,.71));
        if(opacity<.005 || x< -fs || x>w+fs || yy< -fs || yy>h+fs) continue;
        const angle=g.tilt*curve*(g.keep?1-move:1);
        const u=Math.cos(angle)*fs*dpr/48,v=Math.sin(angle)*fs*dpr/48;
        ctx.setTransform(u,v,-v,u,dpr*x,dpr*yy);
        ctx.globalAlpha=opacity;
        ctx.fillStyle="#291309";
        ctx.fillText(g.c,0,0);
      }
    }
    ctx.setTransform(dpr,0,0,dpr,0,0);
    ctx.globalAlpha=1;
    const at=ease(t,wipeFrom,wipeTo);
    if(at>0){
      const uncover=(p,operation)=>{
        ctx.globalCompositeOperation=operation;
        ctx.beginPath();
        ctx.moveTo(frame.x-9,frame.y-9);
        for(const [x,y] of brush.points(p)) ctx.lineTo(frame.x+x*frame.w,frame.y+y*frame.h);
        ctx.lineTo(frame.x-9,frame.y+frame.h+9);
        ctx.fill();
      };
      ctx.fillStyle="#ff6c37";
      uncover(at+.014,"source-over");
      // Outside the clip, whose soft edge would leave a thin outline.
      ctx.restore();
      uncover(at,"destination-out");
      ctx.globalCompositeOperation="source-over";
    } else ctx.restore();
  }
  // The moment the edge of the brush reaches a point given in fractions of the frame.
  function wipeTime(x,y){
    const p=clamp(brush.reach(x,y));
    return mix(wipeFrom,wipeTo,.5-Math.sin(Math.asin(1-2*p)/3));
  }

  function cancel(){
    clearTimeout(autoplayTimer);autoplayTimer=0;
    cancelAnimationFrame(introFrame);
    introFrame=0;
  }
  function play(to,ms){
    cancel();
    const from=position;
    let start;
    function tick(now) {
      start??=now;
      const q=clamp((now-start)/ms);
      const base=mix(from,to,q);
      draw(manual?base:base+(scene(progress())-introEnd)*ease(base,0,.32));
      introFrame=q<1?requestAnimationFrame(tick):0;
    }
    introFrame=requestAnimationFrame(tick);
  }

  function progress(){
    data ||= measure();
    return clamp(-story.getBoundingClientRect().top/data.travel);
  }
  function follow(){
    scheduled=0;
    if(!enabled()||document.hidden)return;
    const p=progress();
    if(manual && p>=.86)return;
    if(!manual && (autoplayTimer || introFrame)){
      if(p===0)return;
      if(p<.19){
        if(autoplayTimer)play(introEnd,730);
        return;
      }
    }
    if(manual && document.activeElement?.closest(".demo")) document.activeElement.blur();
    manual=false;
    cancel();
    const t=scene(p);
    if (Math.abs(t-position)>.00001 || (t===1&&position!==1)) draw(t);
  }
  function queue(){ if(!scheduled && enabled()) scheduled=requestAnimationFrame(follow); }
  function start(){
    cancel();
    data=null;
    manual=false;
    if(!enabled()){
      for (const el of [nav,intro,file,canvas,dock,view,backdrop]) {
        el.removeAttribute("style"); el.removeAttribute("aria-hidden");
      }
      hero.classList.remove("away");
      dock.classList.add("available");
      canvas.width=canvas.height=0;
      return;
    }
    const p=progress();
    if(p>0){draw(scene(p));return;}
    draw(0);
    autoplayTimer=setTimeout(()=>{autoplayTimer=0;play(introEnd,1080);},410);
  }
  function takeOver(){
    if(!enabled())return;
    cancel();
    if(!manual && progress()<.93){
      scrollTo(0,Math.round(data.travel*.93));
      draw(1);
    }
    manual=true;
  }
  function go(i,replay=false){
    if(!enabled()){
      controls.forEach((b,index)=>b.setAttribute("aria-pressed",String(index===i)));
      (i?view:file).scrollIntoView({block:"center"});
    } else {
      takeOver();
      if(replay)draw(0);
      play(i,Math.max(1,Math.abs(i-position)*3400));
    }
    one(".announce").textContent=(i?"apivo request":"YAML file")+", size "+sizeValue();
  }
  controls.forEach((button,i)=>button.addEventListener("click",()=>go(i)));
  one(".replay").addEventListener("click",()=>go(1,true));
  dock.addEventListener("focusin",takeOver);
  scrub.addEventListener("input",()=>{
    const t=+scrub.value/100;
    takeOver();
    draw(t);
  });
  one(".sizes").addEventListener("change",()=>{
    cancel();
    one("[data-size]").textContent=sizeValue();
    if(enabled()){data=null;draw(position);}
    one(".announce").textContent="Sample size "+sizeValue()+" in both views.";
  });
  one(".swatches").addEventListener("focusin",()=>{if(enabled()){cancel();draw(1);}});
  one(".swatches").addEventListener("click",()=>{if(enabled()){cancel();draw(1);}});
  hero.addEventListener("focusin",()=>{
    if(enabled() && hero.classList.contains("away")){
      manual=false; cancel(); scrollTo(0,0); draw(introEnd);
    }
  });
  window.addEventListener("scroll",queue,{passive:true});
  window.addEventListener("resize",()=>{
    data=null;
    if(!enabled())return;
    if(manual||introFrame||autoplayTimer)draw(position);
    else {position=-1;queue();}
  });
  function hide(){
    if(!enabled())return;
    if(introFrame||autoplayTimer){cancel();autoplayTimer=0;draw(manual?1:introEnd);}
  }
  window.addEventListener("pagehide",hide);
  window.addEventListener("pageshow",queue);
  document.addEventListener("visibilitychange",()=>document.hidden?hide():queue());
  motion.addEventListener("change",start);
  document.fonts.ready.then(start);
})();
