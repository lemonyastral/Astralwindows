import cv2,glob,os
S='/home/claude/astralwindows/site/film/'; os.makedirs(S+'s',exist_ok=True)
n=0
for f in sorted(glob.glob('/home/claude/film/f/*.png')):
    o=os.path.basename(f)[:4]+'.webp'
    if os.path.exists(S+o) and os.path.getmtime(S+o)>os.path.getmtime(f): continue
    im=cv2.imread(f)
    if im is None: continue
    cv2.imwrite(S+o,im,[cv2.IMWRITE_WEBP_QUALITY,84]); cv2.imwrite(S+'s/'+o,cv2.resize(im,(1120,630),interpolation=cv2.INTER_AREA),[cv2.IMWRITE_WEBP_QUALITY,80]); n+=1
print(n)
