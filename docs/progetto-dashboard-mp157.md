# Progetto: Dashboard prestazioni PC su STM32MP157F-DK2

> Documento di lavoro del progetto: raccoglie le decisioni prese, le specifiche, le procedure già provate e lo stato attuale.
> Ultimo aggiornamento: 28 novembre 2026.
>
> **Come leggerlo**
> - Sezione **0**: decisioni prese (la fonte di verità: se qualcosa nelle sezioni successive la contraddice, vale la 0).
> - Sezioni **1-10**: contesto, hardware, architettura e roadmap iniziale (alcune parti sono bozze, segnate come tali).
> - Sezioni **11-15**: specifiche di design, procedura per scrivere la SD, agent Python, stato e prossimi passi, come lavoriamo.
> - Sezione **16**: riferimenti.
>
> Per riprendere il lavoro in una nuova chat: leggi la sezione 0 e la sezione 14 (stato attuale), poi allega i file su cui vuoi lavorare.

---

## 0. Decisioni prese (25/11/2026)

| Tema | Decisione |
|---|---|
| PC da monitorare | **Windows 11 Pro**. Fisso: Ryzen 5 3600 + RTX 2070 (ci si gioca). Portatile: i5-13500H + RTX 4060 Laptop (secondario) |
| Agent | **Leggero, solo raccolta dati.** Base senza driver kernel: contatori Windows (CPU, RAM, rete, dischi) + NVML (GPU). Temperatura CPU tramite **LibreHardwareMonitor con PawnIO** (provare; FACEIT blocca sia PawnIO sia WinRing0), campo opzionale che si può spegnere. **Verificato sul fisso (27/11):** PawnIO è già installato (pacchetto driver di Windows, avvio a richiesta); c'è anche il vecchio WinRing0 1.2 del 2010 (non lo usiamo e non lo tocchiamo). Il software del GPU holder Z-X6 (`GPULCD.exe`) non porta driver nella sua cartella. **Agent Python v0** (`agent.py`, psutil + NVML): una riga JSON ogni 0,5 s, la connessione TCP la apre l'agent verso la board (la board ascolta, es. porta 7777), riconnessione automatica. Campo `cpu.temp` per ora `null` |
| Portatile | Lettura dGPU anche se la tiene sveglia: quando si gioca è alimentato |
| Collegamento | Sviluppo in rete (Ethernet/Wi-Fi); a regime scelta aperta tra **Wi-Fi** (unico modo per avere **un solo cavo** sulla scrivania: solo alimentazione CN6, perché CN6 non ha linee dati USB e CN7 in modalità device non alimenta la board) oppure **USB gadget NCM** su CN7 (2 cavi: CN6 + CN7). Il protocollo TCP JSON è identico nei due casi |
| Cavi in sviluppo | 3: CN6 alimentazione (USB-C ↔ USB-C, alimentatore 5 V / 3 A), CN11 ST-LINK (micro-USB dati), CN7 dati verso il PC (USB-C ↔ A o C) |
| microSD | Nuova Kingston 16 GB. **Niente lettore**: si scrive con STM32CubeProgrammer via CN7 (boot switch su OFF). Per immagini successive: `ums 0 mmc 0` da U-Boot e Rufus/balenaEtcher. **Stato (27/11): la Kingston SDCA10 16 GB non viene rilevata** (il flash arriva fino a `mmc device 0 not found`, anche dopo pulizia contatti). La SD originale parte regolarmente, quindi lo slot è a posto. Da comprare una **SanDisk microSDHC 32 GB Class 10 / UHS-I (U1)** (originale, da negozio serio) e riprovare con lo stesso `.tsv` e il Binaries path `...\images\stm32mp1` |
| Sistema | Prima l'ultimo **Starter Package** ST (scaricato: ecosistema **v7.0.0**, `FLASH-stm32mp1-openstlinux-6.18-yocto-wrynose-mpu-v26.11.06.tar.gz`, kernel 6.18), con **STM32CubeProgrammer 2.24.0**. Poi **Buildroot** leggero |
| Alimentazione | Preferito: alimentatore USB-C ↔ C che dichiara **5 V ⎓ 3 A**. Un alimentatore USB-A → C funziona, ma la board rileva "500 mA" (LED rosso lampeggia 2 volte) e continua il boot: va bene per i test leggeri, sconsigliato a regime |
| Orientamento | **Orizzontale (800×480)** |
| UI | **LVGL** (C, leggero, riusabile anche sulla H7B3). Design: **"liquid glass" minimal, moderno, curato da designer, niente estetica "AI cheap"**. Vetro finto: sfondo pre-sfocato statico + pannelli traslucidi, niente blur in tempo reale |
| Pulsanti | I 2 user button per cambiare schermata o altro: da decidere più avanti |
| Schermate | **Home** (ora, data, pulsante `⚙` Impostazioni, meteo, musica, stats PC) · **Musica** · **Meteo dettagliato** · **Shortcuts personalizzabili** · **Audio deck** (volume per app) · **Orologio ambient** (stile StandBy, senza dock) · **Impostazioni** (`⚙`: Chiaro/Scuro, lingua `IT/EN`, 6 palette accenti *Ghiaccio/Salvia/Ambra/Lavanda/Grafite/Borgogna*, luminosità, StandBy auto, città meteo con **Catania** predefinita, soglia temperatura, intervallo, toggle PawnIO, diagnostica board). Processi: forse più avanti |

---

## 1. Obiettivo

Costruire un **display di monitoraggio stile "RivaTuner"** per un PC desktop, simile ai piccoli schermi "sensor panel" che si trovano su AliExpress, ma fatto da noi e con una grafica curata:

- **Metriche base:** carico CPU (totale e per core), carico GPU, RAM, VRAM, temperature CPU/GPU, frequenze, ventole, rete, dischi.
- **Ispirazione:** il progetto open source **PhoneBox** (ersinkoc/phonebox), da cui prendere idee e architettura, non il codice.
- **Vincolo:** il sistema deve restare leggero. La board non deve mai andare in crisi (RAM, CPU, temperatura).

---

## 2. Hardware scelto

**STM32MP157F-DK2** (confermato dall'etichetta `DK32MP157F2` sul retro della board).

| Componente | Dettaglio |
|---|---|
| SoC | STM32MP157F: 2× Cortex-A7 fino a 800 MHz + 1× Cortex-M4 (core real-time) |
| RAM | 512 MB DDR3L |
| GPU | GPU 3D Vivante (OpenGL ES 2.0) |
| Display | 4" TFT 480×800 MIPI-DSI, touch capacitivo (nativo **verticale**: per l'orizzontale serve ruotare) |
| Connettività | Wi-Fi 2.4 GHz + Bluetooth LE, Ethernet 1 Gbit, 4× USB-A host, 1× USB-C DRP (OTG), HDMI |
| Storage | microSD (il DK2 non ha memoria di boot interna: **tutto il sistema sta sulla microSD**) |
| Debug | ST-LINK/V2-1 integrato (porta seriale virtuale + debug) |
| Espansioni | Header GPIO stile Raspberry Pi, connettori Arduino Uno |

### 2.1 La microSD originale

La board è arrivata con una microSD già programmata. **Non la tocchiamo**: va etichettata e messa da parte. Usiamo una microSD nuova.

Visto che sul DK2 il sistema operativo sta tutto sulla microSD, cambiare scheda **non modifica nulla della board**. Per tornare allo stato originale basta rimettere la vecchia SD.

---

## 3. Connettori e cavi (importante)

| Connettore | Cosa fa | Serve? |
|---|---|---|
| **CN6**, USB-C "power" | **Alimentazione** 5 V / 3 A | Sempre |
| **CN11**, micro-USB ST-LINK | Console seriale di Linux (porta COM virtuale sul PC) + debug JTAG/SWD (soprattutto per il Cortex-M4) | Molto utile in sviluppo, non serve a regime |
| **CN7**, USB-C DRP (OTG) | Porta dati USB: programmazione della SD via STM32CubeProgrammer (modalità DFU), oppure **USB gadget** verso il PC (rete o seriale su USB) | Opzionale: dipende da come colleghiamo il PC |
| RJ45 Ethernet | Rete cablata | Comodo in sviluppo (SSH) |

### 3.1 Chiarimento su ST-LINK e alimentazione

- Sono **due cose diverse**: è corretto che vadano collegati separatamente.
- **Sulla MP157 l'ST-LINK non serve per "caricare il firmware" Linux.** Su un microcontrollore (come la H7) si flasha tramite ST-LINK. Qui invece il sistema si scrive **sulla microSD**, in due modi:
  1. dal PC con un lettore di SD (immagine raw scritta con `dd`, balenaEtcher o simili);
  2. con **STM32CubeProgrammer** via **USB-C CN7**, mettendo la board in modalità "Forced USB boot".
- L'ST-LINK serve soprattutto per la **console seriale** (vedere i log di boot, entrare nel sistema anche senza rete) e per il **debug del Cortex-M4**.

### 3.2 Alimentazione: attenzione

- Serve un alimentatore **USB-C 5 V / 3 A conforme allo standard**, con cavo **USB-C ↔ USB-C**.
- Con un cavo USB-A → USB-C o un alimentatore non conforme, al boot compare l'avviso *"500mA power supply detected"* oppure *"ERROR USB TYPE-C connection in unattached mode"*. La board legge le linee CC per verificare che l'alimentatore dichiari 3 A.
- La board **non ha Power Delivery**: usa sempre e solo 5 V. **Non ha protezione da sovratensione** sull'ingresso 5 V, quindi meglio un alimentatore certificato.
- **Non alimentarla dai 5 V degli header GPIO/Arduino**: ST lo sconsiglia, le piste non sono garantite per 3 A.
- **Alimentazione dal PC:** una porta USB-A del PC (500–900 mA) **non basta**. Una porta USB-C del PC che dichiara 3 A *potrebbe* funzionare: da testare. In pratica la scelta più sicura è un alimentatore dedicato.
- Ci sono segnalazioni di DK2 che scaldano molto: **monitoriamo la temperatura del SoC** fin dall'inizio, e valutiamo un piccolo dissipatore.

### 3.3 Boot switch (SW1, sul retro)

| Modalità | BOOT0 | BOOT2 |
|---|---|---|
| **Boot da microSD** (uso normale) | 1 (ON) | 1 (ON) |
| Forced USB boot (programmazione con STM32CubeProgrammer via CN7) | 0 | 0 |
| Engineering boot (debug del solo M4) | 0 | 1 |

### 3.4 Setup consigliato per lo sviluppo

1. Alimentatore 5 V / 3 A su **CN6**
2. Cavo micro-USB su **CN11** → PC (console seriale, 115200 8N1)
3. Cavo Ethernet oppure Wi-Fi configurato (per SSH e copia file)
4. (Solo se serve) cavo USB-C su **CN7** → PC

### 3.5 Da procurare

- [ ] microSD nuova: **SanDisk microSDHC 32 GB, Class 10 / UHS-I (U1)** (la Kingston SDCA10 16 GB non viene rilevata dalla board)
- [ ] Alimentatore USB-C 5 V / 3 A certificato + cavo USB-C ↔ USB-C (il cavo C-C è incluso nel kit; l'alimentatore no)
- [ ] Cavo micro-USB ↔ USB-A (per l'ST-LINK, non incluso)
- [ ] (Opzionale) Cavo USB-C ↔ USB-A/C per CN7
- [ ] (Opzionale) Dissipatore adesivo per il SoC
- [x] ~~Lettore di microSD per il PC~~ (non serve: si scrive via CN7, vedi sezione 0)

---

## 4. Cosa fa PhoneBox (e cosa ci interessa)

PhoneBox trasforma un vecchio telefono Android in un pannello da scrivania per il PC. È diviso in due parti:

**Agent sul PC (.NET 10)**
- Raccoglie i dati: su Windows usa i contatori di sistema, `nvidia-smi` per le GPU NVIDIA e **LibreHardwareMonitor** per gli altri sensori (temperature, ventole…).
- Espone una pagina di impostazioni nel browser su `127.0.0.1:8765` (solo locale).
- I comandi e le credenziali restano sul PC. Il telefono chiede solo di eseguire "azioni" tramite un ID.

**Collegamento**
- **USB:** `adb reverse` (il telefono raggiunge una porta locale del PC attraverso il cavo), su TLS con certificato fissato.
- **Wi-Fi:** HTTPS sulla porta 8766, certificato fissato + abbinamento con QR code/chiave.

**App sul telefono (Kotlin)**
- WebView a schermo intero che esegue i widget in JavaScript semplice.
- Più pagine sfogliabili, griglia 12×6, oltre 120 widget.
- "Smart Stack": più mini-widget in un solo riquadro.

**Cosa NON ci serve:** quote AI, sessioni Claude Code/Codex, GitHub, OBS, Home Assistant, webhook… Almeno per ora.

### 4.1 Idee da "rubare" a PhoneBox

- [ ] **Separazione agent / display**: tutta la logica e i sensori sul PC, la board fa solo da schermo intelligente
- [ ] **Layout configurabile** (file JSON con griglia e widget), modificabile senza ricompilare
- [ ] **Pagine multiple con swipe** (es. pagina 1 panoramica, pagina 2 dettaglio CPU per core, pagina 3 rete/dischi)
- [ ] **Pagina impostazioni servita dall'agent sul PC**, per scegliere metriche, colori e layout dal browser
- [ ] **Abbinamento con token** (se usiamo il Wi-Fi), per non esporre dati in rete
- [ ] **Azioni touch per ID**: pulsanti sulla board che eseguono comandi configurati sul PC (es. muto, play/pausa, profilo ventole). Il comando vero resta sul PC.
- [ ] Widget extra "carini": orologio, brano in riproduzione, volume, grafico storico degli ultimi 60 s

---

## 5. Architettura proposta

```
┌──────────────────────── PC ────────────────────────┐        ┌────────────── STM32MP157F-DK2 ──────────────┐
│                                                     │        │                                              │
│  Sensori (LHM / nvidia-smi / psutil / hwmon)        │        │  Linux leggero (Buildroot o OpenSTLinux)     │
│        │                                            │        │        │                                     │
│        ▼                                            │  Wi-Fi │        ▼                                     │
│  Agent (Python, poi eventualmente C#/Rust)  ────────┼── o ──►│  App dashboard (LVGL o Qt su DRM/KMS)        │
│   - legge i sensori ogni 500 ms                     │  USB   │   - riceve i pacchetti                       │
│   - invia pacchetti JSON                            │        │   - disegna widget e grafici                 │
│   - pagina impostazioni locale                      │        │   - touch → richieste di "azioni" per ID     │
│                                                     │        │                                              │
└─────────────────────────────────────────────────────┘        └──────────────────────────────────────────────┘
```

### 5.1 Protocollo (prima bozza: il formato reale dell'agent v0 è nella sezione 13.2)

Indipendente dal trasporto: lo stesso formato funziona su TCP/WebSocket (Wi-Fi o rete via USB) e su seriale.

Un messaggio JSON per riga (`\n` come separatore), 2 volte al secondo. Circa 0,5–1 KB a messaggio: banda trascurabile.

```json
{
  "v": 1,
  "ts": 1764072000,
  "cpu":  { "load": 23.5, "temp": 54.0, "clk_mhz": 4200, "cores": [12, 40, 8, 33] },
  "gpu":  { "load": 41.0, "temp": 61.0, "vram_used_mb": 3120, "vram_total_mb": 8192, "power_w": 120 },
  "ram":  { "used_mb": 11200, "total_mb": 32768 },
  "net":  { "up_kbps": 120, "down_kbps": 3400 },
  "disk": [ { "name": "C:", "used_pct": 71.2 } ],
  "fans": [ { "name": "CPU", "rpm": 1150 } ]
}
```

Più avanti valutiamo un formato binario (MessagePack/CBOR) se servisse risparmiare CPU sulla board. Probabilmente non servirà.

---

## 6. Da dove prendere i dati (lato PC)

> ✅ **Deciso:** Windows 11 Pro, GPU NVIDIA (RTX 2070 sul fisso, RTX 4060 Laptop sul portatile). La parte Linux sotto resta come riferimento, non serve per ora.

### Windows
- **psutil** (Python): carico CPU, RAM, rete, dischi. Facile, ma **niente temperature**.
- **LibreHardwareMonitor** (libreria .NET, usata anche da PhoneBox): temperature, ventole, frequenze, GPU. Richiede **privilegi di amministratore** per molti sensori. *Da verificare:* lo stato del driver kernel che usa, perché il vecchio driver WinRing0 è stato segnalato dagli antivirus.
- **nvidia-smi / NVML** (`pynvml`): carico, temperatura, VRAM e potenza delle GPU NVIDIA, senza privilegi speciali.
- **Alternativa:** HWiNFO con "shared memory" (molto completo; *da verificare* i limiti della versione gratuita).

### Linux
- **psutil** + `/sys/class/hwmon` (o `lm-sensors`): CPU, RAM, temperature, ventole.
- **NVIDIA:** NVML / `nvidia-smi`. **AMD:** sysfs `amdgpu` (`gpu_busy_percent`, hwmon).

### Piano
1. Prototipo dell'agent in **Python** (veloce da scrivere e da provare).
2. Se poi vogliamo un eseguibile unico, che parte con Windows e si mette nella tray: valutare C# (riusando LibreHardwareMonitor) o Rust.

---

## 7. Come collegare la board al PC

| | **Wi-Fi** | **USB (gadget su CN7)** |
|---|---|---|
| Cavi verso il PC | Nessuno (solo alimentazione) | 1 cavo dati (+ alimentazione separata) |
| Come funziona | La board si collega alla rete di casa, l'agent le manda i dati via TCP/WebSocket. Scoperta automatica con mDNS (`dashboard.local`) | La USB-C della board si presenta al PC come **scheda di rete** (NCM/RNDIS) o come **porta seriale** (ACM) |
| Pro | Zero fili verso il desktop, board posizionabile ovunque | Nessuna configurazione di rete, latenza stabile, nessun dato in Wi-Fi |
| Contro | Dipende dalla rete, serve abbinamento/sicurezza | Driver lato Windows da verificare (NCM/RNDIS), CN7 non alimenta la board |

**Nota:** "via USB" **non** vuol dire "un solo cavo". La board va comunque alimentata da CN6. Il PC potrebbe alimentarla solo da una porta USB-C che dichiara 3 A (da testare).

**Proposta:** sviluppiamo con **Ethernet/Wi-Fi**, che è più comodo per SSH e debug, e teniamo il protocollo indipendente dal trasporto. Più avanti proviamo anche l'USB gadget e scegliamo quello che si comporta meglio sulla scrivania.

---

## 8. Linux sulla board: quanto leggero?

### Opzione A: OpenSTLinux Starter Package (ufficiale ST)
- Immagine pronta, con Weston (compositor grafico), demo, driver GPU e Wi-Fi già funzionanti.
- Ottima come **punto di partenza e riferimento** ("funziona tutto l'hardware?").
- Pesante per l'uso finale: molti servizi che non ci servono.

### Opzione B: Buildroot (consigliata per il prodotto finale)
- Bootlin mantiene il supporto Buildroot per le STM32MP1, con configurazioni pronte anche per **STM32MP157F-DK2** (repository `buildroot-external-st`, varianti "minimal" e "demo").
- Sistema minimo: kernel + BusyBox + solo la nostra app. Boot di pochi secondi, poca RAM usata, nessun servizio inutile.
- Contro: va configurato a mano (Wi-Fi, driver GPU se usiamo Qt/OpenGL, rotazione display…).

### Opzione C: Yocto/OpenSTLinux personalizzato
- È il "modo ST" per i prodotti finali. Molto potente, ma curva di apprendimento ripida e build lunghe.

**Percorso proposto:** A per partire → B per la versione definitiva.

### 8.1 Interfaccia grafica sulla board

| Opzione | Peso | Note |
|---|---|---|
| **LVGL** su DRM/fbdev | Leggerissimo | Ideale per dashboard e gauge. Niente compositor. Rendering software (a 800×480 va bene se ridisegniamo solo le parti che cambiano) |
| **Qt Quick** su EGLFS | Medio | Animazioni fluide con la GPU, QML comodo per la grafica. Serve lo stack GPU |
| Browser leggero (WPE/cog) + HTML/JS | Pesante | Riusa lo stile "widget web" di PhoneBox, ma rischia di essere lento sui Cortex-A7 |

**Proposta iniziale:** **LVGL**. È il più leggero, adatto ai gauge stile RivaTuner/AliExpress, e lascia molto margine alla board.

### 8.2 Budget risorse (per non impallare la board)

Obiettivi indicativi per l'app della dashboard a regime:
- **RAM:** < 50 MB per l'app (su 512 MB totali)
- **CPU:** < 30 % medio su un core a 2 aggiornamenti al secondo
- **Temperatura SoC:** da misurare. Teniamola lontana dai limiti con un margine ampio
- **Frame rate:** 30 fps sono più che sufficienti. Ridisegnare solo le parti che cambiano

Comandi utili per misurare:
```sh
free -m                                         # RAM
top                                             # CPU per processo
cat /sys/class/thermal/thermal_zone0/temp       # temperatura SoC (millesimi di °C)
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq   # frequenza CPU
```

Il **Cortex-M4** resta libero per eventuali funzioni real-time: LED di stato, ventola PWM pilotata in base alla temperatura del PC, pulsanti fisici.

---

## 9. Roadmap

### Fase 0: Preparazione
- [ ] Procurarsi il materiale (sezione 3.5)
- [ ] Etichettare e mettere da parte la microSD originale
- [ ] Installare sul PC: STM32CubeProgrammer, un terminale seriale (PuTTY, minicom o simili), un client SSH

### Fase 1: Board di base funzionante
- [ ] Scrivere l'OpenSTLinux Starter Package sulla nuova microSD
- [ ] Boot da SD (BOOT0 = ON, BOOT2 = ON) e accesso dalla console seriale ST-LINK
- [ ] Configurare la rete (Ethernet, poi Wi-Fi) e accedere via SSH
- [ ] Misurare a riposo: RAM libera, carico CPU, temperatura SoC

### Fase 2: Agent sul PC
- [x] Script Python che legge CPU/RAM/rete/dischi con psutil e li stampa in JSON (`agent.py` v0, verificato anche sul fisso Windows 11 con `.venv`)
- [x] Aggiungere GPU (NVML): verificato sulla **RTX 2070** (carico, temperatura, VRAM, potenza, ventola, clock). Temperature CPU (PawnIO `2.2.0.0`, avvio a richiesta per amministratori) ancora da integrare
- [x] Inviare i dati via TCP (`--send IP:PORTA`, riconnessione automatica): verificato dal vivo contro il simulatore LVGL su `127.0.0.1:7777`

### Fase 3: Prima dashboard
- [x] Simulatore nativo Windows (`dashboard/`, C11 + LVGL v9.2.2, 800×480) con ricevitore TCP `:7777`, font Inter con cifre tabulari (`tnum`), temi Chiaro/Scuro *Liquid Glass*, **Home**, **Dock** e **Orologio ambient** (più bozze interattive di Musica, Meteo, Shortcuts, Audio deck)
- [ ] Cross-compilazione ed esecuzione sulla board reale (appena pronta la microSD)
- [ ] Rotazione orizzontale del display (800×480) sulla board

### Fase 4: Linux leggero
- [ ] Immagine Buildroot minimale con la sola app dashboard e avvio automatico
- [ ] Ottimizzare il tempo di boot
- [ ] Verificare il budget risorse (sezione 8.2)

### Fase 5: Extra ispirati a PhoneBox
- [ ] Layout in JSON e più pagine con swipe
- [ ] Pagina impostazioni dell'agent sul PC
- [ ] Azioni touch per ID (media, volume, scorciatoie)
- [ ] Trasporto USB gadget come alternativa al Wi-Fi
- [ ] Abbinamento con token / sicurezza

---

## 10. Domande aperte

1. ~~Sistema operativo del PC~~ → Windows 11 Pro (sezione 0)
2. ~~GPU del PC~~ → NVIDIA RTX 2070 / RTX 4060 Laptop (sezione 0)
3. ~~Wi-Fi o USB~~ → USB NCM a regime, rete in sviluppo (sezione 0)
4. ~~Orientamento del display~~ → orizzontale 800×480 (sezione 0)
5. ~~Stile grafico~~ → liquid glass minimale azzurro ghiaccio, temi chiaro/scuro (sezione 11)
6. Interessa usare il **Cortex-M4** (ventola, LED, pulsanti) o lo lasciamo per dopo? → per dopo; i 2 user button per ora restano da decidere
7. Dove starà la board sulla scrivania? (Serve un supporto o un case? Come passano i cavi?)
8. **Fonti dati delle schermate non-PC** (da decidere, vedi 11.4): meteo, musica in riproduzione, volume per app, azioni degli Shortcuts
9. **Lingua e unità**: interfaccia in italiano, °C, formato 24 h (assunto dal layout: confermare)
10. **Temperatura CPU**: PawnIO è già sul fisso, ma va verificato che la versione di LibreHardwareMonitor che useremo lo supporti per il Ryzen 5 3600 e per l'i5-13500H
11. **Processi**: schermata opzionale, da valutare dopo la Home

---

## 11. Design: specifiche (bozza estetica approvata il 27/11)

Il design è stato fatto prima, come layout su canvas (artifact **"Desk Panel MP157 — layout"**, 13 tavole 800×480: 6 schermate in tema chiaro, 6 in tema scuro, più il dock). Il codice sulla board lo traduce da lì. I dati nelle tavole sono segnaposto (`[Città]`, `[Titolo del brano]`, `[Artista]`).

### 11.1 Principi

- **Liquid glass minimale, azzurro ghiaccio**, con **un solo colore d'accento** (blu). Niente neon, niente gradienti decorativi sugli elementi.
- Presi dai riferimenti (dashboard celeste, schermata bento, schermata trasparente di Home Assistant) i **principi**, non i layout: etichette piccole maiuscole spaziate, numeri grandi e sottili, riquadri molto arrotondati, barra di navigazione a pillola, gauge ad arco, **colore che cambia con lo stato** (es. temperatura alta in arancio).
- **Stesso layout nei due temi**: cambia solo la tavolozza.
- **Vetro finto**: sfondo statico già sfocato + pannelli semitrasparenti. **Niente blur in tempo reale** (troppo pesante per la board).
- Aree toccabili di almeno **44 px**.

### 11.2 Token (valori esatti usati nel layout)

| Token | Chiaro | Scuro |
|---|---|---|
| `ink` (testo principale) | `#0E2236` | `#EAF2FB` |
| `mute` (testo secondario) | `#526479` | `#97A9BF` |
| `glass` (pannello) | `rgba(255,255,255,.58)` | `rgba(255,255,255,.07)` |
| `edge` (bordo pannello) | `rgba(255,255,255,.90)` | `rgba(255,255,255,.13)` |
| `line` (tracce, divisori) | `rgba(14,34,54,.09)` | `rgba(255,255,255,.09)` |
| `acc` (accento) | `#0A6CF0` | `#4C9BFF` |
| `accSoft` (sfondo icone) | `rgba(10,108,240,.12)` | `rgba(76,155,255,.18)` |
| `warm` (allerta) | `#A84A08` | `#FFA04D` |
| `ok` (stato ok) | `#16834F` | `#3DD68C` |
| `onAcc` (testo sull'accento) | `#FFFFFF` | `#06121F` |
| Ombra pannello | `0 10px 30px rgba(40,90,140,.12)` | `0 12px 32px rgba(0,0,0,.38)` |
| Sfondo | due radiali (`#CDE5FA` in alto a sinistra, `#BCD9F5` in basso a destra) su gradiente 160° `#EDF5FC → #DDEBF8` | radiali `#173A63` e `#10304F` su gradiente 160° `#08111F → #0B192C` |

### 11.3 Tipografia e forme

- Font **Inter**, cifre tabulari (`tnum`) per evitare che i numeri "ballino".
- **Etichette**: 11 px, MAIUSCOLO, spaziatura 0,08 em, peso 500, colore `mute`.
- **Numeri grandi**: peso **300**, spaziatura -0,03 em (gauge 32 px, valori RAM/VRAM 24 px, rete 18 px, orologio ambient 170 px). L'unità accanto al numero è più piccola e in `mute`.
- **Pannelli**: raggio 22 px, bordo 1 px `edge`, sfondo `glass`, ombra.
- **Gauge ad arco**: 120 px, arco di 270° (traccia `line`, valore `acc`), tratto 9 px con estremità arrotondate, numero al centro.
- **Barre** RAM/VRAM: 6 px, estremità arrotondate.
- **Dock**: pillola 316×56 con 6 icone (home, musica, meteo, shortcuts, audio, orologio); la voce attiva è evidenziata.
- Dimensione schermo: **800×480** (orizzontale).

### 11.4 Schermate

| Schermata | Contenuto | Dati / da decidere |
|---|---|---|
| **Home** | Ora e data, meteo sintetico, mini-player musica, gauge CPU e GPU (carico, temperatura, frequenza, potenza GPU), barre RAM e VRAM, rete (↓ ↑) | Stats dall'agent (fatto). Meteo e musica: vedi sotto |
| **Musica** | Copertina, titolo, artista, avanzamento, precedente / play-pausa / successivo | Brano in riproduzione e comandi: da fare lato PC (proposta: sessione multimediale di Windows, quindi Spotify, browser, ecc.) |
| **Meteo** | Meteo dettagliato (temperatura attuale, min/max, ore successive, giorni successivi) | Fonte da scegliere. Proposta: un servizio senza chiave API (es. Open-Meteo), con la città scelta nelle impostazioni |
| **Shortcuts** | 8 riquadri personalizzabili, pulsanti "Modifica" e "Aggiungi" | Meccanismo ispirato a PhoneBox: la board manda solo l'**ID** dell'azione, il comando vero sta sul PC |
| **Audio deck** | 6 cursori verticali (volume per applicazione) con muto | Volume per app su Windows: da fare lato PC (proposta: API audio di Windows). Serve per regolare la musica dei singoli programmi senza passare da Windows |
| **Orologio ambient** | Orologio grande e pulito, stile StandBy dell'iPhone, scuro di default, link per tornare alla Home | Solo ora e data |

Scartato di PhoneBox: Dashboard (uguale alla Home), tutta la parte AI/Codex, le altre schermate. **Processi**: forse più avanti.

### 11.5 Riferimenti visivi

Tre immagini raccolte dall'utente (dashboard celeste, schermata bento, dashboard trasparente di Home Assistant): da ricordare come ispirazione dei principi sopra, non da copiare.

---

## 12. Procedura: scrivere la microSD con STM32CubeProgrammer (via USB, senza lettore)

> Seguita davvero il 27/11/2026. Le lezioni imparate sono nelle tabelle degli errori.

### 12.1 Prima di cominciare

- Su PC: **STM32CubeProgrammer 2.24.0** installato, più il driver **"STM32 Bootloader"** (installato con lo script `STM32 Bootloader.bat` fornito con CubeProgrammer). Starter Package scompattato (percorso di esempio: `...\Starter Package\stm32mp1-openstlinux-6.18-yocto-wrynose-mpu-v26.11.06\`).
- Cavi: alimentazione su **CN6**, cavo **dati** (non solo ricarica) da **CN7** al PC. Se il PC non vede nulla, cambiare il cavo è la prima cosa da provare.
- **Boot switch (SW1, sul retro) entrambi su OFF** (verso il basso) = modalità USB. In Gestione dispositivi deve comparire **"STM32 Bootloader"**.
- Nello slot c'è la **microSD nuova** (non l'originale), spinta fino al clic.

### 12.2 Passi

1. In CubeProgrammer scegli **USB** come modalità di connessione, premi **Refresh** e poi **Connect**.
2. Nella schermata di programmazione (Erasing & Programming) apri il file `.tsv`: `images\stm32mp1\flashlayout_st-image-weston\optee\FlashLayout_sdcard_stm32mp157f-dk2-optee.tsv`. Devono comparire **14 partizioni**.
3. **Binaries path = `...\images\stm32mp1`** (la cartella che contiene `arm-trusted-firmware`, `fip` e `flashlayout_st-image-weston`), **non** la cartella `optee`.
4. Premi **Download** e aspetta. Nel log si vedono prima il TF-A e il FIP, poi il flash delle partizioni.
5. A fine scrittura: spegni, metti **entrambi gli switch su ON** (verso l'alto), riaccendi.
6. **Primo avvio: circa 2 minuti** (compaiono il logo U-Boot, poi quello Linux, poi Weston). Gli avvii successivi sono sotto i 20 secondi.
7. Console seriale: porta COM di CN11, **115200 8N1**.

### 12.3 Errori incontrati e cosa significano

| Sintomo / messaggio | Causa | Soluzione |
|---|---|---|
| Windows non vede la board | Cavo solo ricarica o switch non su OFF | Cavo dati; switch su OFF |
| `Error: File does not exist: ...\optee/arm-trusted-firmware/tf-a-...-programmer-usb.stm32` e `TSV flashing service failed` | Binaries path sbagliato (puntava a `optee`) | Reset, Refresh/Connect, Binaries path = `...\images\stm32mp1` |
| `Error: Message from Embedded Flash Loader : mmc device 0 not found` e `system is going to reboot` | **La board non rileva la microSD** (TF-A e FIP erano stati caricati bene) | Rimettere la scheda a fondo, provare un'altra scheda. Verificare lo slot con la SD originale a switch ON (senza premere Download). Se parte, il problema è la scheda |

### 12.4 Stato della scheda

- **Kingston SDCA10 16 GB**: non rilevata dalla board (provata più volte, contatti puliti). Probabile incompatibilità: ST verifica solo SanDisk Class 10 UHS-I.
- La **SD originale parte** (OpenSTLinux), quindi lo slot funziona. **Non va riscritta**: va solo rimessa al sicuro.
- **Da comprare**: **SanDisk microSDHC 32 GB, Class 10 / UHS-I (U1)**, originale e da un negozio serio (le contraffatte danno gli stessi problemi). Capacità sopra i 32 GB (SDXC) non serve. Velocità A1/A2 o oltre U1 non cambiano nulla.
- La scheda **non va formattata** prima: il flash scrive da solo tabella delle partizioni e partizioni.

### 12.5 LED e alimentazione (promemoria)

- LED rosso che lampeggia **due volte**: alimentatore da 500 mA riconosciuto (tipico con cavi A→C), il boot continua. Lampeggio **continuo**: Type-C non collegato o non conforme, il boot si ferma.
- LED verde fisso (lato Ethernet / alimentazione): osservato sulla board con alimentazione e cavo dati collegati correttamente.

---

## 13. Agent Windows (Python v0)

File: `agent.py` + `requirements.txt` (`psutil`, `nvidia-ml-py`). Python 3.13 già presente sul fisso.

### 13.1 Uso

```
pip install -r requirements.txt
python agent.py --once                      # una misura e esce (per provare)
python agent.py                             # una riga JSON ogni 0,5 s su schermo
python agent.py --send IP_BOARD:7777        # invia le righe alla board via TCP
python agent.py --interval 1.0              # cambia la frequenza (secondi)
```

L'agent **apre lui la connessione verso la board** (che ascolta, porta 7777 proposta): connessione in uscita, quindi nessun avviso del firewall di Windows. Se la board non c'è o si spegne, **riprova da solo** (ogni 3 s al primo tentativo, 1 s dopo una caduta).

### 13.2 Formato dei messaggi (versione 1)

Una riga JSON per campione, terminata da `\n`. Un campo non disponibile vale `null`.

```json
{"v":1,"host":"PC-NAME","ts":1795771649.893,
 "cpu":{"load":23.5,"freq_mhz":3600,"temp":null},
 "ram":{"used_pct":35.0,"used_gb":11.2,"total_gb":31.9},
 "gpu":{"name":"NVIDIA GeForce RTX 2070","load":41,"temp":61,"vram_used_mb":3120,
        "vram_total_mb":8192,"power_w":120.5,"fan_pct":45,"clock_mhz":1800},
 "net":{"up_kbps":120.0,"down_kbps":3400.0},
 "disk":{"read_mbps":0.5,"write_mbps":0.1,"sys_used_pct":71.2},
 "battery":{"pct":84,"plugged":true}}
```

Differenze dalla bozza della sezione 5.1: aggiunti `host` (per distinguere fisso e portatile), `battery` (solo sul portatile), lettura/scrittura del disco, nome GPU, ventola e frequenza GPU; **non ci sono ancora** i carichi per core e le ventole del case.

### 13.3 Stato e limiti

- Provato su Linux (JSON, invio TCP, riconnessione). **Da provare sul fisso Windows**, soprattutto la parte **GPU NVIDIA**.
- `cpu.temp` è sempre `null`: la lettura passerà da **LibreHardwareMonitor con PawnIO** (già installato sul fisso, vedi sezione 0), come funzione **opzionale e spegnibile** (alcuni anti-cheat, come FACEIT, bloccano questi driver).
- La frequenza CPU di `psutil` su Windows indica un valore indicativo, non il clock istantaneo reale di ogni core.
- `fan_pct` può mancare sui portatili.
- Eseguibile unico con avvio automatico e icona nella tray: più avanti (Python solo per il prototipo).
- Ancora da fare lato PC per le altre schermate: musica, volume per app, esecuzione delle azioni degli Shortcuts (sezione 11.4).

---

## 14. Stato attuale e prossimi passi (28/11/2026)

**Fatto**
- [x] Decisioni di progetto (sezione 0) e layout approvato (sezione 11)
- [x] CubeProgrammer 2.24.0, Starter Package scaricato, board riconosciuta in modalità USB
- [x] Verificato che la SD originale parte e che lo slot funziona
- [x] Agent Python v0 provato e verificato sul fisso Windows 11 (`.venv`, Python 3.13.17): CPU, RAM, rete, disco I/O e NVML sulla RTX 2070 funzionanti
- [x] Controllati i driver sul fisso: PawnIO `2.2.0.0` presente nel DriverStore (`SERVICE_DEMAND_START`, soli amministratori); WinRing0 vecchio presente ma non usato
- [x] **Riorganizzazione professionale per GitHub (`zChronoX/DeskPanel`) + CI/CD GitHub Actions**:
  - Struttura modulare pulita (`firmware/`, `pc-agent/`, `installer/`, `scripts/`, `assets/`, `docs/`), `README.md`, `LICENSE` (MIT), `.gitignore`, `.gitattributes` e workflow `.github/workflows/build.yml` (compilazione automatica ARM Linux + Windows Installer + pubblicazione automatica nelle *GitHub Releases* su tag `v*`).
- [x] **Ottimizzazioni v1.1 Firmware Embedded + UX Smart Windows (senza microSD)**:
  - **Dual-Core Cortex-A7 + SIMD NEON** in LVGL (`LV_DRAW_SW_DRAW_UNIT_CNT = 2`, `LV_DRAW_SW_ASM_NEON`) + disattivazione console blanking kernel 6.18 in `run_board.sh` / `desk-panel.service`.
  - **Sincronizzazione istantanea ora locale dal PC** (`ts` + `tz_off` + `clock_settime` automatico su Linux, zero dipendenza da batteria tampone RTC o NTP lento).
  - **Swipe Orizzontale Touch** tra le schermate principali con blocco automatico durante il trascinamento degli slider volume/luminosità.
  - **Sincronizzazione StandBy / Buio `0%` col Monitor PC e `Win+L`** (`WM_WTSSESSION_CHANGE` + `GUID_CONSOLE_DISPLAY_STATE`), menu rapido avanzato nella **System Tray** e **codice di sicurezza LAN opzionale** bidirezionale (`PC ↔ Board`).
- [x] **Agent Windows nativo in Rust (`pc-agent/` → `desk_panel_agent.exe`) + Pannello Desktop *Liquid Glass* + Installer `DeskPanel_Setup.exe`**:
  - Sostituisce il prototipo Python e la pagina web con un **singolo eseguibile nativo Rust** (`x86_64-pc-windows-gnu`, stile software GPU Holder Z-X6): in background gira come puro processo Win32 nella System Tray (~8 MB RAM, 0% GPU) e su doppio clic (o dal pulsante `"App PC"` sulla board) avvia il **pannello desktop nativo in stile *Liquid Glass*** (`pc-agent/src/ui/`: barra laterale a 5 sezioni con icone vettoriali custom, font **Inter** Regular/Medium/SemiBold, KPI card con sparkline in tempo reale, zero emoji, rilascio totale della memoria grafica alla chiusura).
  - **Auto-Discovery UDP sulla rete locale (Powerline Ethernet ↔ Wi-Fi 2.4 GHz)** su porta `:7777`: rileva automaticamente l'IP della STM32MP157F-DK2 in Wi-Fi senza configurare IP fissi, e sincronizza in tempo reale tutte le impostazioni PC ↔ Board (`set_board_cfg` / `board_state`).
  - **Installer Windows (`installer/DeskPanel_Setup.exe`, Inno Setup 6)**: installa eseguibile, icona, helper opzionale PawnIO e avvio automatico al login di Windows.
- [x] Progetto C + **LVGL v9.2.2** (`firmware/`) completo e verificato su Windows + **binario ARM Linux già cross-compilato** (inclusi **Punto 4**, **Auto-Discovery UDP** e script Wi-Fi/systemd):
  - **Binario ARM Cortex-A7 statico pronto** (`firmware/dist/desk_panel`, compilato con `arm-linux-gnueabihf-gcc -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard -static` senza dipendenze esterne), con **rotazione automatica `480×800 → 800×480`** (`90°`/`270°` invertibile con `Ruota 180°`), **auto-rilevamento touch capacitivo**, risponditore **UDP Discovery `:7777`**, script `firmware/scripts/setup_wifi.sh`, servizio `firmware/scripts/desk-panel.service` e deploy `scripts/deploy-board.ps1`.
  - **Copertina brano reale + Tinta adattiva (Punto 4A)**: lettura stream `thumbnail` dalla sessione multimediale di Windows 11 (Spotify, YouTube e YouTube Music su Chrome), ritaglio 1:1 senza bande nere, calcolo colore dominante e invio JPEG solo al cambio traccia; decodifica in RAM (`TJpgDec`) `310×310` e `42×42` con angoli arrotondati anti-alias.
  - **Dettaglio ultimi 60 secondi CPU e GPU (Punto 4B)**: tap su CPU o GPU apre il grafico storico carico/temperatura, statistiche Min/Media/Picco, le **12 barre per-thread** del Ryzen 5 3600 e la telemetria della RTX 2070 (Potenza W, VRAM MB, Clock MHz, Ventola %).
  - **Tasti fisici `USER1`/`USER2` + Backlight DSI + Auto-Dim (Punti 4C e 4E)** e **Latenza Ping RTT (Punto 4D)**.
  - **Temperatura CPU opzionale via LibreHardwareMonitor + PawnIO** (`pc-agent/pawnio-helper/`, `.NET 8`): spenta di default (zero processi/handle aperti, sicuro per FACEIT).

**In corso / bloccato**
- [ ] Scrivere l'immagine sulla microSD nuova: **bloccato** finché non si acquista la **SanDisk 32 GB** (sezione 12.4)

**Dopo**
- [ ] Primo avvio da SD, console seriale, rete e SSH, misure a riposo (RAM, CPU, temperatura SoC)
- [ ] Deploy immediato sulla board con `.\scripts\deploy-board.ps1 <IP_BOARD> -InstallService -StartNow` e verifica touch/display/backlight/pulsanti reali
- [ ] Linux leggero con Buildroot, scelta finale Wi-Fi (1 cavo) vs USB gadget NCM (2 cavi)

---

## 15. Come lavoriamo (e come far fare una review)

- **Un passo alla volta**: prima design, poi codice; l'hardware con una guida semplice e verificata.
- **Per una code/bug review**: allega i file (o incolla il codice) e dì cosa fa e cosa succede di strano. Se c'è un errore, incolla il **log completo** (come per CubeProgrammer, è stato quello a farci trovare i problemi). Segno nelle risposte quali controlli ho fatto davvero (letto il codice, eseguito, provato) e quali no.
- **Quando aggiorno questo documento**, aggiorno la data in alto e la sezione 14.
- **Non si tocca la SD originale** della board (sezione 2.1).

---

## 16. Riferimenti

- PhoneBox: https://github.com/ersinkoc/phonebox
- Pagina prodotto ST: https://www.st.com/en/evaluation-tools/stm32mp157f-dk2.html
- Wiki ST, descrizione hardware DKx (connettori, boot switch): https://wiki.st.com/stm32mpu/wiki/STM32MP157x-DKx_-_hardware_description
- Wiki ST, primo avvio delle Discovery kit: https://wiki.st.com/stm32mpu/wiki/STM32MP15_Discovery_kits_-_starting_for_the_first_time
- Wiki ST, ottimizzazione del tempo di boot: https://wiki.st.com/stm32mpu/index.php/How_to_optimize_the_boot_time
- Bootlin, Buildroot per STM32MP1: https://bootlin.com/blog/tag/stm32mp1/
- Bootlin, sistema Linux minimale per STM32MP157-DK2: https://bootlin.com/?p=12496
