**Kb. 10–20 mA folyamatos áram elegendő (tipikusan már ~9–15 mA körül is megvan a >200 µA), a biztonság kedvéért 15–20 mA-t ajánlok.**

### Számítás vázlata (adatlapi adatok alapján)
- **SFH 7250 IR LED** (850 nm): tipikus radiáns intenzitás \(I_e \approx 10\) mW/sr \(I_F = 70\) mA-nél (min. ~6,3 mW/sr). Max. folyamatos \(I_F = 70\) mA.
- **SFH 331 fototranzisztor** (vevő rész): \(I_{PCE} \geq 16\) µA \(E_e = 0{,}1\) mW/cm²-nél (\(\lambda \approx 950\) nm, \(V_{CE} = 5\) V). A spektrális érzékenység 850 nm-nél is magas (a csúcshoz közel, jellemzően 80–90+% tartományban).

**1 cm távolságon (tengelyirányban):**
- \(E_e \approx I_e / r^2\) (r = 0,01 m).  
  \(I_e = 10\) mW/sr esetén \(E_e \approx 10\) mW/cm².
- Lineáris tartományban: 200 µA-hez szükséges \(E_e > (200/16) \times 0{,}1 \approx 1{,}25\) mW/cm² → szükséges \(I_e > \approx 1{,}25\) mW/sr.
- Arányosítva a 70 mA-es értékkel: tipikus esetben ~9 mA, minimális intenzitás esetén ~14 mA körül.

A fényerő–áram karakterisztika az alacsony áramoknál közel lineáris, a csomagolás mérete (chip ~0,2 × 0,2 mm) 1 cm-en még jól közelíthető pontszerű forrással, és a ±60°-os félérték-szög is kedvező.

### Gyakorlati megjegyzések
- 15–20 mA folyamatos árammal stabilan >200 µA fotoáramot kapsz (tartalék a toleranciákra, spektrális eltérésre, nem tökéletes illesztésre és esetleges koszos/szennyezett optikára).
- A max. 70 mA-t ne lépd túl folyamatosan; impulzusüzemben (rövid, kis kitöltési tényező) sokkal magasabb áram is megengedett.
- Mérj konkrétan a saját elrendezésedben (távolság, tengelyillesztés, \(V_{CE}\)), mert a pontos érték függ a mechanikai illesztéstől és a fototranzisztor terhelésétől.
- A két eszköz hasonló Multi TOPLED tokozású, a fototranzisztor-paramétereik közel azonosak.

Ha pontosabb számítást vagy a karakterisztika-görbéket szeretnél, vagy impulzusüzemről van szó, írd meg a részleteket.
