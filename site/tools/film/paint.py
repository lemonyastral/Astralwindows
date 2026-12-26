import cv2, numpy as np, cairocffi as c, math
T='/home/claude/film/tex/'; O='/home/claude/film/tex0/'
def hue(img, sel=None):
    """Rainbow -> Astral's own pink, violet, blue. Brightness and detail stay."""
    h=cv2.cvtColor(img,cv2.COLOR_BGR2HSV); H=h[...,0].astype(np.float32)/180
    t=1-np.abs(2*H-1); n=(112+t*(168-112)).astype(np.uint8)
    s=h[...,1]; h2=h.copy(); h2[...,0]=n; h2[...,1]=cv2.LUT(s,np.clip(np.arange(256)*1.0,0,235).astype(np.uint8))
    o=cv2.cvtColor(h2,cv2.COLOR_HSV2BGR)
    if sel is not None: o=np.where(sel[...,None],o,img)
    return o
for i in (12,13,3,1):
    im=cv2.imread(O+f'{i}.png',cv2.IMREAD_UNCHANGED); a=im[...,3:] if im.shape[2]==4 else None; b=hue(im[...,:3])
    cv2.imwrite(T+f'{i}.png', np.dstack([b,a]) if a is not None else b)
def logo(x,cx,cy,r,col):
    x.set_source_rgb(*col); x.save(); x.translate(cx,cy); x.rotate(-.42)
    x.save(); x.scale(1,.42); x.arc(0,0,r,0,2*math.pi); x.restore(); x.set_line_width(r*.16); x.stroke()
    x.restore(); x.save(); x.translate(cx,cy); x.rotate(-.42)
    x.move_to(0,-r*.55); x.curve_to(r*.1,-r*.1,r*.1,-r*.1,r*.55,0); x.curve_to(r*.1,r*.1,r*.1,r*.1,0,r*.55); x.curve_to(-r*.1,r*.1,-r*.1,r*.1,-r*.55,0); x.curve_to(-r*.1,-r*.1,-r*.1,-r*.1,0,-r*.55); x.fill(); x.restore()
def word(x,s,px,py,size,sp,col):
    x.select_font_face('Inter',c.FONT_SLANT_NORMAL,c.FONT_WEIGHT_BOLD); x.set_font_size(size); x.set_source_rgb(*col)
    for ch in s: x.move_to(px,py); x.show_text(ch); px+=x.text_extents(ch)[4]+sp
    return px
def to(s): return np.frombuffer(s.get_data(),np.uint8).reshape(s.get_height(),s.get_width(),4)
# front panel, 2048x430
im=cv2.imread(O+'17.png')[...,:3]; h,w=im.shape[:2]
s=c.ImageSurface(c.FORMAT_ARGB32,w,h); x=c.Context(s)
g=c.LinearGradient(0,0,0,h); g.add_color_stop_rgb(0,.90,.905,.93); g.add_color_stop_rgb(1,.80,.81,.85); x.set_source(g); x.paint()
logo(x,190,215,74,(.12,.11,.16)); e=word(x,'ASTRAL',310,252,104,30,(.12,.11,.16))
g=c.LinearGradient(1050,0,1950,0); g.add_color_stop_rgb(0,1,.25,.6); g.add_color_stop_rgb(.5,.62,.36,1); g.add_color_stop_rgb(1,.3,.62,1); x.set_source(g); x.rectangle(1050,212,900,8); x.fill()
cv2.imwrite(T+'17.png',to(s)[...,:3])
# pump cap
im=cv2.imread(O+'5.png',cv2.IMREAD_UNCHANGED); b=hue(im[...,:3]); H,W=im.shape[:2]
s=c.ImageSurface(c.FORMAT_ARGB32,W,H); x=c.Context(s); cx,cy=1028,665
g=c.RadialGradient(cx-90,cy-120,20,cx,cy,272); g.add_color_stop_rgb(0,.13,.11,.17); g.add_color_stop_rgb(1,.02,.015,.03); x.set_source(g); x.arc(cx,cy,272,0,2*math.pi); x.fill()
logo(x,cx,cy,165,(.93,.86,1))
o=to(s).astype(np.float32); al=o[...,3:]/255; b=(b*(1-al)+o[...,:3]).astype(np.uint8)
cv2.imwrite('/tmp/cap.png',b); cv2.imwrite(T+'5.png',np.dstack([b,im[...,3]]) if im.shape[2]==4 else b)
