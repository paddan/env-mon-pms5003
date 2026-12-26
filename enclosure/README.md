# Luft 118 – provutgåva

Bordslåda för ESP32-C3 Super Mini, PMS5003, BME280 och stående 2,8-tums TFT. Yttermått 118 × 104 × 43 mm utan skruvskallar. Radie 7 mm. Alla mått i mm.

Lådan är ritad för Super Mini. Passningen för XIAO ESP32C6, särskilt USB-kontaktens läge, är inte kontrollerad.

## Utskrift

Importera en STL åt gången, centrera på byggplattan och behåll 100 % skala. Välj exempelvis PETG, 0,4 mm munstycke, 0,2 mm lager, fyra vägglinjer och 20 % fyllning. Delarna ligger med plan sida nedåt. Kontrollera bryggan över USB-uttaget (15 mm) i slicern. Använd lokalt stöd där vid behov.

1. Test.stl är en 0,8 mm tunn provram. Lägg den över tänd skärm. Kontrollera att 45 × 59 mm visar hela bilden. Prova att förskjuta kretskortet i höjdled. Kontrollera separat att kortet ryms mellan styrningarna med 54 mm fri bredd. Sikta på högst 53,4 mm kortbredd. Skärmbilden i projektet saknar måttskala.
2. Front.stl skrivs med utsidan nedåt. Fäst displayen med tunn dubbelhäftande monteringstejp på ramens fasta kanter. Undvik belastning på glas, flexkabel och kontakt. Styrningarna låser inte kortet.
3. Base.stl skrivs med öppningen uppåt. Kontrollera passningen innan något limmas.

## Montering

- Prova PMS5003 i facket 39 × 50,4 mm. Rikta luftportarna mot sidogallret och kabeln inåt. Använd tunn tejp under sensorn och håll in- och utlopp fria. Kontrollera att luften inte cirkulerar tillbaka mellan portarna.
- Rikta ESP32-kortets USB-kontakt mot sidoöppningen 15 × 10 mm. Passa in med kabel ansluten. Använd isolerande tejp eller distans under kortet. Öppningens underkant ligger 0,6 mm över innergolvet.
- Placera BME280 vid bakstyckets övre ventilationsslitsar, bort från processorn och partikelgivarens utblås. Fäst kortets kant på massivt material. Lämna sensoröppningen fri.
- Prova fronten utan skruvar. Kontrollera ledningsdragning, kontakthöjd och skärmens orientering. Invändigt djup är 37,6 mm.
- Använd fyra 3 × 12 mm plastskruvar med kullrigt huvud. Frontens hål är 3,5 mm och stolparnas pilothål 2,6 mm, 14 mm djupa. Hålbild 104 × 90 mm. Dra försiktigt för hand. Vid M3-maskinskruv behöver hålen gängas.
- Jämför klimatvärden före och efter montering när temperaturen stabiliserats. Håll ventilationsöppningarna fria.

## Anpassning

Öppna Luft118.sc i SolidCraft. WindowW och WindowH styr både provram och front. Exportera ändrade delar var för sig. Luft118.step innehåller alla tre delarna utlagda bredvid varandra. Den fysiska passningen och luftflödet är inte provade.
