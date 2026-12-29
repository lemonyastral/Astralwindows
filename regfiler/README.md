# Dina egna tweaks

Lägg en `.reg`-fil här, så blir den en ruta i Astral som man slår på och av. En fil blir en ruta.

## Så gör du
1. Döp filen till det som ska stå på rutan, på engelska. Exempel: `Faster menus.reg`
2. Klicka på **Add file** → **Upload files** här på GitHub och dra in filen. Du kan också välja **Create new file** och klistra in koden.
3. Klicka på **Commit changes**.
4. Öppna **Actions** högst upp. Klicka på den översta körningen. Där står det om filen gick bra, eller vad som är fel.

Rutan kommer till användarna när nästa version av Astral släpps.

## Så ska filen se ut
```
Windows Registry Editor Version 5.00

; Text: Menus open without a delay
; Risk: Menus can open by mistake

[HKEY_CURRENT_USER\Software\Example]
"MenuSpeed"=dword:00000001
```
Raderna `Text` och `Risk` får du hoppa över. `Text` blir den lilla texten på rutan. `Risk` blir varningen, annars används en vanlig varning.

## Bra att veta
- Rutan hamnar under **Experimental** med en varning, och går att ångra.
- Värden som redan finns i Astral stoppas, så att inget blir dubbelt.
- Virusskydd, brandvägg, uppdateringar, inloggning och liknande stoppas.
- Tjänster, drivrutinsvärden för ett visst kort och rader som tar bort något (`=-` eller `[-...]`) stoppas. Skicka sådana filer till Claude.
- Testet ser om filen är rätt skriven. Det ser inte om tweaken ger mer FPS.
- Byt inte namn på en fil som redan är släppt. Då räknas den som en ny tweak.
