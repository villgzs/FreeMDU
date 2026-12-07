Ahhoz, hogy az **SFH 331** fototranzisztorban $1\text{ cm}$ ($0{,}01\text{ m}$) távolságból legalább **$200\ \mu\text{A}$** ($0{,}2\text{ mA}$) kollektoráram ($I_C$) folyjon, tipikusan **$10\text{–}15\text{ mA}$** körüli nyitóirányú áramot ($I_F$) érdemes adnod az **SFH 7250** IR LED-nek (biztonsági tartalékkal, szórás és szögeltérés ellen pedig **$15\text{–}20\text{ mA}$-t**).

A pontos számítás menete az OSRAM/ams-OSRAM adatlapok jellemző paraméterei alapján:

### 1. A vevő (SFH 331) érzékenysége

* **Típus:** NPN szilícium fototranzisztor ($850\text{–}950\text{ nm}$ tartományra optimalizálva, csúcsérzékenység $\approx 880\text{ nm}$-en).
* **Típus szerinti fényérzékenység ($S_{CE}$):** Tipikusan **$1{,}5\text{–}2{,}0\ \mu\text{A} / (\mu\text{W}/\text{cm}^2)$** (gyakori megadás: $0{,}5\text{ mW}/\text{cm}^2$ megvilágításnál $I_{CE} \approx 0{,}8\text{–}1{,}0\text{ mA}$).
* **Szükséges besugárzási teljesítménysűrűség ($E_e$):**

$$E_e = \frac{I_C}{S_{CE}} = \frac{200\ \mu\text{A}}{1{,}8\ \mu\text{A}/(\mu\text{W}/\text{cm}^2)} \approx 110\ \mu\text{W}/\text{cm}^2 = 0{,}11\text{ mW}/\text{cm}^2$$



*(Megjegyzés: $1\text{ cm}$-es távolságnál a pontszerű közelítés már eléggé közel van a nyaláb szélességéhez, ezért érdemes legalább $0{,}15\text{–}0{,}2\text{ mW}/\text{cm}^2$-re tervezni.)*

### 2. Az adó (SFH 7250) sugárzási teljesítménye

* **Típus:** Kombinált/SMD IR adó-vevő vagy IR LED ($850\text{–}880\text{ nm}$ hullámhossz, nyílásszög jellemzően $\pm 20^\circ\text{–}25^\circ$ vagy lencsétől függően $\pm 50^\circ$).
* **Sugárzási intenzitás ($I_e$):** $I_F = 20\text{ mA}$ mellett a keskenyebb nyílásszögű IR LED-eknél jellemzően **$3\text{–}6\text{ mW/sr}$**, szélesebb nyílásszögű SMD kiviteleknél **$1{,}5\text{–}2{,}5\text{ mW/sr}$**.
* **Kapcsolat a távolsággal ($d = 1\text{ cm}$):**

$$I_e = E_e \cdot d^2 = 0{,}15\text{ mW/cm}^2 \cdot (1\text{ cm})^2 = 0{,}15\text{ mW/sr}$$



### 3. Szükséges LED-áram ($I_F$) és előtét-ellenállás

* Mivel a sugárzási intenzitás nagyjából lineárisan arányos a nyitóárammal ($I_F$), még egy kisebb intenzitású ($I_e \approx 2\text{ mW/sr}$ @ $20\text{ mA}$) tok esetén is:

$$I_F \approx 20\text{ mA} \cdot \frac{0{,}15\text{ mW/sr}}{2\text{ mW/sr}} \approx 1{,}5\text{–}3\text{ mA}$$


* **Miért érdemes mégis $10\text{–}20\text{ mA}$-t választani?**
1. **Közeli zóna (Near-field) veszteség:** $1\text{ cm}$-en az adó és a vevő lencséjének geometriája és az esetleges néhány fokos tengelyeltérés (off-axis) könnyen felezi-harmadolja a hasznos fényáramot.
2. **Alkatrész-szórás:** Az SFH 331 érzékenységi csoporttól (binning) függően $2\text{–}3\times$-os szórást mutathat, a legkisebb bin esetén akár $3\text{–}4\times$ nagyobb fényerő kell.
3. **Belső áthallás / külső fény:** Ha az SFH 7250 reflexiós vagy résoptikai elrendezésben működik, a mechanikai árnyékolás és a nyitási küszöb miatt biztonságosabb a $15\text{–}20\text{ mA}$-es munkapont.



### Javasolt előtét-ellenállás ($I_F \approx 15\text{ mA}$ céláramhoz)

Az SFH 7250 IR LED nyitófeszültsége $U_F \approx 1{,}3\text{–}1{,}5\text{ V}$:

* **$3{,}3\text{ V}$ tápfeszültségnél:**

$$R = \frac{3{,}3\text{ V} - 1{,}4\text{ V}}{0{,}015\text{ A}} \approx 127\ \Omega \rightarrow \mathbf{120\ \Omega} \text{ vagy } \mathbf{130\ \Omega}$$


* **$5\text{ V}$ tápfeszültségnél:**

$$R = \frac{5\text{ V} - 1{,}4\text{ V}}{0{,}015\text{ A}} = 240\ \Omega \rightarrow \mathbf{220\ \Omega} \text{ vagy } \mathbf{240\ \Omega}$$



*(Tipp: Ha az SFH 331 kollektorában például egy $10\text{ k}\Omega$-os munkaellenállás van $3{,}3\text{ V}$-on, akkor $200\ \mu\text{A}$ áramnál $2\text{ V}$ feszültségesés keletkezik rajta, ami már biztosan áthúzza egy mikrovezérlő digitális bemenetét logikai alacsony szintre.)*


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
