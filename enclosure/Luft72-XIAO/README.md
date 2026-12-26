# Luft 72 XIAO – provutgåva

Bordslåda för Seeed XIAO ESP32C6, PMS5003, BME280 och stående 2,8-tums TFT med lödda ledningar. Yttermått 72 × 98 × 43 mm, plus kuddar undertill. Alla mått i mm. Lådan för ESP32-C3 Super Mini finns kvar i mappen ovanför.

![Lådan i tre vyer](Luft72-XIAO.png)

Lådan är bara kontrollerad digitalt. Passform, luftflöde och temperatur är inte provade.

## Måttkällor

| Del | Mått | Källa |
|:----|:-----|:------|
| PMS5003 | 50 × 38 × 20,9, luftöppningarnas lägen | Plantowers datablad V2.3 |
| XIAO ESP32C6 | 21 × 17,8 | Seeeds wiki |
| XIAO: USB-kontaktens utstick, cirka 1,85 | uppskattat | Seeeds stiftbild |
| Displaykort | 82 × 51, hål 45 × 75, glaset 4 framför kortet | uppmätt |
| Displayens bildyta | 60 × 46, 14 från överkanten och 8 från nederkanten | uppmätt |
| Displayglasets längd | cirka 69 | uppskattat, mät före utskrift |
| BME280-kort | 14 × 11, hål i ena hörnet | uppmätt |
| BME280: hålets mitt 2,5 från kanterna | antaget | |
| Nanotejp bakom PMS5003 | 2 | antaget, ändra PmsTape |

## Utskrift

PETG, 0,4 mm munstycke, 0,2 mm lager, fyra vägglinjer och 20 % fyllning. Filerna ligger rätt vända och behöver inget stöd. De längsta bryggorna är 3,4 mm. Stoppet framför XIAO-kortet sticker ut 2 mm.

1. Skriv ut TestDisplay.stl och TestXiao.stl först. Kontrollera att displaykortets fyra hål träffar stolparna, att glaset går fritt mellan dem, att hela bilden syns och att en USB-kabel går i botten.
2. Ändra annars HoleX, HoleY, LcdThick, WindowW, WindowH eller WindowMargin i Luft72-XIAO.sc. Displayhålen tål cirka 0,6 mm fel åt varje håll med M2-skruv.
3. Skriv ut Base.stl och Front.stl.

## Montering

- **PMS5003:** etiketten framåt och luftöppningarna mot höger vägg, de små insugshålen nedåt. Ställ sensorn på de två klackarna och fäst den mot bakväggen med nanotejp. Täck inga lufthål. Metallhöljet är jordat och får inte röra andra ledare. Dra kabeln uppåt eller framåt, för det är knappt 8 mm till XIAO-kortet.
- **XIAO:** sätt 1 mm dubbelhäftande skumtejp på tungan. Komponentsidan ska vara uppåt och USB bakåt. Löd ledningarna först. Luta in USB-kontakten i hålet och tryck ner framkanten bakom stoppet. Bara tejpen håller kortet när kabeln dras ut.
- **BME280:** fäst kortets överkant på klacken i bottenfacket, med tejp eller en skruv i något av de två hålen på 2,1 mm. Håll sensorn fri. Dra ledningarna genom urtaget i hyllan.
- **Display:** stiftlisten nedåt. Fäst med fyra M2 × 5 självgängande skruvar. Dra löst, så att glaset inte belastas.
- **Front:** fyra M3 × 12 försänkta plastskruvar.
- **Kuddar:** sätt fyra självhäftande kuddar, minst 3 mm höga, i hörnen på undersidan. Täck inte luftspalterna.
- **Extern antenn:** borra vid behov upp det tunna runda fältet på insidan av bakstycket, 6,5 mm. Det är 0,6 mm tjockt.

Lämna höger sida fri. Insug och utblås sitter på samma sida utan avskiljare, så sensorn kan suga in en del av sin egen luft. Ställ lådan minst 20 cm över golvet, enligt databladet för PMS5003.
