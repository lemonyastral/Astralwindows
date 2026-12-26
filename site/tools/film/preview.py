import base64,re,json,glob,os
r='/home/claude/astralwindows/site/'; O='/home/claude/preview/'
M={'webp':'image/webp','mp4':'video/mp4','woff2':'font/woff2'}
b=lambda p:base64.b64encode(open(r+p,'rb').read()).decode(); d=lambda p:f"data:{M[p.rsplit('.',1)[1]]};base64,"+b(p)
h=open(r+'index.html',encoding='utf-8').read(); css=open(r+'style.css').read(); js=open(r+'app.js',encoding='utf-8').read()
css=re.sub(r'url\((fonts/[^)]+)\)',lambda m:f'url({d(m[1])})',css)
h=re.sub(r'<link rel="(preload|canonical|icon)"[^>]*>\n?','',h).replace('<link rel="stylesheet" href="style.css">',f'<style>{css}</style>')
h=h.replace('src="media/benchmark.webp"',f'src="{d("media/benchmark.webp")}"').replace('href="villkor.html#','href="#fragor" data-x="')
med={'media/'+os.path.basename(f):d('media/'+os.path.basename(f)) for f in glob.glob(r+'media/*')}
for name,pre in (('film-large.js','film/'),('film-small.js','film/s/')):
    open(O+name,'w').write('window.FILM=Object.assign(window.FILM||{},'+json.dumps({f'{pre}{i:04d}.webp':b(f'{pre}{i:04d}.webp') for i in range(241)})+');')
def rep(a,c):
    global js
    assert a in js,a
    js=js.replace(a,c)
rep('location.protocol === "file:"','false')
rep('await fetch(src)','await window.PIC(src)')
for a in('`media/${m}-poster.webp`','`media/${m}.mp4`','`media/${m}.webp`'): rep(a,f'window.P[{a}]')
pic='''window.P=%s;window.PK={};window.PIC=async(s)=>{const f=s.includes("/s/")?"film-small.js":"film-large.js";await(PK[f]||(PK[f]=new Promise((a,b)=>{const e=document.createElement("script");e.src=f;e.onload=a;e.onerror=b;document.head.append(e)})));const t=atob(FILM[s]),u=new Uint8Array(t.length);for(let i=0;i<u.length;i++)u[i]=t.charCodeAt(i);await new Promise(r=>setTimeout(r));return{ok:true,blob:async()=>new Blob([u],{type:"image/webp"})}};'''%json.dumps(med)
h=h.replace('<script src="tweaks.js"></script>','<script>'+open(r+'tweaks.js',encoding='utf-8').read()+pic+'</script>').replace('<script src="app.js"></script>','<script>'+js+'</script>')
h=h.replace('</title>','</title>\n<meta name="claude:search" content="Preview of the website for Astral, a free Windows 11 tool for games. A white gaming PC comes apart as you scroll, in a dark purple look. Try the 80 tweaks and see what each one writes. In Swedish and English.">',1)
open(O+'index.html','w',encoding='utf-8').write(h)
