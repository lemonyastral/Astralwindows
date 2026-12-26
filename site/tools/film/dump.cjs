const {chromium}=require('/opt/npm-tools/node_modules/playwright');const fs=require('fs');
let html=fs.readFileSync('/home/claude/web/orig.html','utf8');
const rep=(a,b)=>{if(!html.includes(a))throw Error('no '+a);html=html.replace(a,()=>b)};
rep("function frame(t){requestAnimationFrame(frame);if(!vis)return;","function frame(t){requestAnimationFrame(frame);t=window.__t||0;window.__S={sc:sc,cam:cam,T:T};");
rep("q=Math.min(1,Math.max(0,-rc.top/Math.max(1,rc.height-innerHeight))),s=samp(q)","q=window.__q||0,s=samp(q)");
rep("if(useComp)comp.render();else R.render(sc,cam);","cam.updateMatrixWorld();sc.updateMatrixWorld();window.__n=(window.__n||0)+1;if(window.__draw)R.render(sc,cam);");
fs.writeFileSync('/tmp/patched.html',html);
(async()=>{const b=await chromium.launch({args:['--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist']});
const p=await b.newPage({viewport:{width:1600,height:900},reducedMotion:'reduce'});p.on('pageerror',e=>console.log('ERR',e.message.slice(0,200)));
await p.route(/https?:\/\//,r=>{const u=r.request().url();const m=u.match(/three(?:@|\.js\/r?)(0\.)?128(?:\.0)?\/(.*)$/);if(m){let f='/tmp/t128/package/'+m[2];if(!fs.existsSync(f))f='/tmp/t128/package/build/'+m[2].split('/').pop();if(fs.existsSync(f))return r.fulfill({path:f,contentType:'text/javascript'})}r.abort()});
await p.goto('file:///tmp/patched.html');await p.evaluate(()=>{scrollTo(0,document.getElementById('showroom').offsetTop)});
await p.waitForFunction(()=>window.__n>3,null,{timeout:120000});
const meta=await p.evaluate(()=>{const {sc}=__S;const ms=[];sc.traverse(o=>{if(o.isMesh&&!Array.isArray(o.material))ms.push(o)});window.__M=ms;const tex=new Map();window.__X=tex;
 const tid=t=>{if(!t||!t.image)return null;if(!tex.has(t))tex.set(t,tex.size);return [tex.get(t),t.flipY,t.offset.toArray(),t.repeat.toArray()]};
 return ms.map(o=>{const m=o.material;return {name:o.name,mat:m.name,type:m.type,color:m.color&&m.color.toArray(),rough:m.roughness,metal:m.metalness,op:m.transparent?m.opacity:1,em:m.emissive&&m.emissive.toArray(),emi:m.emissiveIntensity,map:tid(m.map),nm:tid(m.normalMap),rm:tid(m.roughnessMap),mm:tid(m.metalnessMap),eg:tid(m.emissiveMap),cc:m.clearcoat,ns:m.normalScale&&m.normalScale.toArray(),bump:tid(m.bumpMap)}})});
const N=meta.length;console.log('meshes',N);
for(let i=0;i<N;i+=40){const part=await p.evaluate(([a,b])=>__M.slice(a,b).map(o=>{const g=o.geometry,out={};const T=__S.T;for(const k of['position','normal','uv']){const t=g.attributes[k];if(!t)continue;const A=(t.data?t.data.array:t.array),Z=t.normalized?({Int8Array:127,Uint8Array:255,Int16Array:32767,Uint16Array:65535}[A.constructor.name]||1):1;const n=k=='uv'?2:3,arr=new Float32Array(t.count*n);for(let i=0;i<t.count;i++){arr[i*n]=t.getX(i)/Z;arr[i*n+1]=t.getY(i)/Z;if(n>2)arr[i*n+2]=t.getZ(i)/Z}let s='';const u=new Uint8Array(arr.buffer);for(let j=0;j<u.length;j+=30000)s+=String.fromCharCode.apply(null,u.subarray(j,j+30000));out[k]=btoa(s)}
 const c=g.attributes.position.count,ix=g.index?Uint32Array.from(g.index.array):Uint32Array.from({length:c},(_,i)=>i);let s='';const u=new Uint8Array(ix.buffer);for(let j=0;j<u.length;j+=30000)s+=String.fromCharCode.apply(null,u.subarray(j,j+30000));out.index=btoa(s);return out}),[i,i+40]);
 part.forEach((x,j)=>{meta[i+j].geo=x})}
const tx=await p.evaluate(async()=>{const r=[];for(const [t,i] of __X){const c=document.createElement('canvas');c.width=t.image.width;c.height=t.image.height;c.getContext('2d').drawImage(t.image,0,0);r.push([i,c.toDataURL('image/png').split(',')[1]])}return r});
fs.mkdirSync('/home/claude/film/tex',{recursive:true});tx.forEach(([i,d])=>fs.writeFileSync('/home/claude/film/tex/'+i+'.png',Buffer.from(d,'base64')));
const F=[];const K=+process.argv[2]||121;
for(let i=0;i<K;i++){const q=i/(K-1);await p.evaluate(q=>{__q=q;__t=q*9000;window.__n=0},q);await p.waitForFunction(()=>__n>1);
 F.push(await p.evaluate(()=>{const vis=o=>{while(o){if(!o.visible)return false;o=o.parent}return true};const r=x=>Math.round(x*1e5)/1e5;return {cam:__S.cam.matrixWorld.toArray(),proj:__S.cam.projectionMatrix.toArray(),m:__M.map(o=>vis(o)?o.matrixWorld.toArray().map(r):0),op:__M.map(o=>o.material.transparent?r(o.material.opacity):1)}}))}
fs.writeFileSync('/home/claude/film/scene.json',JSON.stringify({meta,F}));console.log('ok',F.length,tx.length,F[0].proj);
await b.close()})().catch(e=>{console.log(e);process.exit(1)})
