# Luft 72 XIAO – provutgåva

Bordslåda för Seeed XIAO ESP32C6, PMS5003, BME280 och stående 2,8-tums TFT med lödda ledningar. Yttermått 72 × 98 × 43 mm, plus 3 mm fötter och 4 mm luftavskiljare på höger sida. Alla mått i mm. Lådan för ESP32-C3 Super Mini finns kvar i mappen ovanför.

![Lådan i tre vyer](Luft72-XIAO.png)

Lådan är bara kontrollerad digitalt. Passform, luftflöde och temperatur är inte provade.

## Måttkällor

| Del | Mått | Källa |
|:----|:-----|:------|
| PMS5003 | 50 × 38 × 20,9, skruvhål 45 × 33, luftöppningarnas lägen | Plantowers datablad V2.3 |
| XIAO ESP32C6 | 21 × 17,8 | Seeeds wiki |
| XIAO: USB-kontaktens utstick, cirka 1,85 | uppskattat | Seeeds stiftbild |
| Displaykort | cirka 50 × 80, hål 44 × 74, håldiameter cirka 3,2 | uppskattat ur foton med linjal |
| Displayens tjocklek framför kortet, 2,4 | antaget | mät före utskrift |
| BME280-kort | högst cirka 15 × 11 | antaget |

## Utskrift

PETG, 0,4 mm munstycke, 0,2 mm lager, fyra vägglinjer och 20 % fyllning. Filerna ligger rätt vända och behöver inget stöd. De längsta bryggorna är 3,4 mm. Spärren över XIAO-kortet sticker ut 2 mm.

1. Skriv ut TestDisplay.stl och TestXiao.stl först. Kontrollera att displaykortets fyra hål träffar stolparna, att hela bilden syns och att en USB-kabel går i botten.
2. Ändra annars HoleX, HoleY, LcdThick, WindowW, WindowH eller WindowMargin i Luft72-XIAO.sc. Displayhålen tål cirka 0,6 mm fel åt varje håll med M2-skruv.
3. Skriv ut Base.stl och Front.stl.

## Montering

- **PMS5003:** etiketten framåt och luftöppningarna mot höger vägg, de små insugshålen nedåt. Skruva bakifrån med M2 × 6 självgängande, försänkta skruvar. De får gå högst 5 mm in i sensorn. Metallhöljet är jordat och får inte röra andra ledare.
- **XIAO:** sätt 1 mm dubbelhäftande skumtejp på tungan. Komponentsidan ska vara uppåt och USB bakåt. Tryck in kortet under spärren. Löd ledningarna först.
- **BME280:** fäst på klacken i bottenfacket med tejp eller en skruv i hålet på 2,1 mm. Håll sensorn fri. Dra ledningarna genom urtaget i hyllan.
- **Display:** stiftlisten nedåt. Fäst med fyra M2 × 5 självgängande skruvar. Dra löst, så att glaset inte belastas.
- **Front:** fyra M3 × 12 försänkta plastskruvar.
- **Extern antenn:** borra vid behov upp det tunna runda fältet på insidan av bakstycket, 6,5 mm. Det är 0,6 mm tjockt.

Lämna höger sida fri. Ställ lådan minst 20 cm över golvet, enligt databladet för PMS5003.
