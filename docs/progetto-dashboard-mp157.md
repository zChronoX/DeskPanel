# Desk Panel MP157 — documento di progetto

> Fonte di verità del progetto: cosa esiste, cosa è stato verificato, come si lavora e cosa resta da fare.
> **Ultimo aggiornamento: 7 dicembre 2026 (`v1.3.0` verificata su hardware; Lotto L / `v1.3.1` completato con lettura CPU da MSI Afterburner e rimozione completa di PawnIO).**
>
> **Per riprendere il lavoro in una nuova chat:** leggi le sezioni **0**, **1** e **8** (piano di lavoro), poi il resto quando serve.
> Ogni affermazione è marcata come **[verificato]** (provato davvero, sulla board o con un test) oppure **[da verificare]**.

---

## 0. Come lavoriamo

- **Un passo alla volta.** Prima il design (tavole approvate), poi il codice. Per l'hardware, una guida semplice e verificata.
- **Nessuna modifica fuori dal piano** (sezione 8) senza chiedere. Le idee nuove vanno in **sezione 9 (To Do / To Test)**.
- **Mai toccare la microSD originale** della board: la board non è dell'utente, la SD originale va solo conservata.
- **Ogni modifica va verificata** prima di dichiararla fatta: compilazione senza warning, test dove possibile, e indicare sempre cosa è stato provato davvero e cosa no (per esempio: le parti Windows non si compilano nel cloud, le compila l'utente).
- **Git: commit e push li fa solo l'utente**, e nella cronologia compare solo lui. Claude prepara le modifiche, indica i file e propone il messaggio di commit, senza co-autori né riferimenti a Claude.
- **Log completi:** se qualcosa non va, si chiede il log completo (terminale SSH, `journalctl`, output PowerShell). È così che sono stati trovati tutti i problemi finora.
- **Quando si aggiorna questo documento:** cambiare la data in alto e la sezione 1.
- Lingua dell'interfaccia: italiano (con inglese come seconda lingua sulla board), °C, formato 24 h.

---

## 1. Stato attuale in breve (4 dicembre 2026)

**Funziona [verificato sulla board reale, 2 dicembre]:**
- Board STM32MP157F-DK2 con **OpenSTLinux** (Starter Package v7.0.0, kernel 6.18) su **microSD SanDisk 32 GB**.
- **Wi-Fi permanente** (rete "Powerline 1", 2,4 GHz) e **avvio automatico** del Desk Panel all'accensione (servizio systemd `desk-panel.service`, Weston disattivato all'avvio).
- Firmware Desk Panel (C11 + LVGL 9.2.2) con **backend DRM/KMS** e rotazione 800×480: tutte le schermate funzionano (Home, Musica con copertina, Meteo, Shortcuts, Audio deck, Orologio), touch e swipe compresi.
- Agent Windows in Rust: trova la board da solo sulla rete (anche con più schede di rete sul PC), manda i dati, riceve i comandi (media, volume per app, shortcuts).
- A regime resta collegato **solo l'alimentatore su CN6**.

**Lotto 0 (3 dicembre): chiuso.** Commit di base `1c31eea` fatto dall'utente. CPU della board [verificato sulla board]: `desk_panel` usa il **27% di un core** in media sulla Home con l'agent collegato (prima della correzione di `lv_delay` era il 100%), RAM del processo 6 MB, sistema 114 MB usati su 385, SoC 40 °C. Dentro il budget (sezione 10) ma vicino al limite del 30%: vedi sezione 9.

**Metodo deciso il 3 dicembre:** Claude scrive i lotti A, B, C, D di fila verificando tutto quello che si può verificare senza board e senza Windows; l'utente fa **tutte le prove alla fine**, con una checklist. Le parti "non alla cieca" (B7, B8, verifica RTSS di C1) si scrivono comunque e si provano alla fine. Ogni lotto viene salvato come istantanea git (albero, non commit) e l'utente fa un commit per lotto con lo script della sezione 8.

**Lotti A–F (`v1.2.0`, 3–4 dicembre): codice, asset, installer Windows e immagine Buildroot minimale completati, pronti per le prove finali e la release.** Dettagli, script dei 6 commit e checklist nella sezione 8.

**Buildroot sulla board (4 dicembre):** l'immagine `v1.2.0` è scritta sulla SanDisk 32 GB. **Wi-Fi permanente [verificato sulla board]** dopo la correzione del driver `brcmfmac` (sezione 8, Lotto F): firmware caricato a 4,6 s, `wlan0` su "Powerline 1" con IP `192.168.1.135`. **Da fare:** la prova completa della sezione 10 su Buildroot e le prove hardware dei lotti A–K. Revisione del codice del 4 dicembre: sezione 7.1.

**Lotti G–K (`v1.3.0`, 5–7 dicembre): rilasciati (`35c5a73`) e verificati su STM32MP157F-DK2 e PC Windows.** Comprende prima configurazione guidata via USB CDC-NCM (`CN7`) con SSH spento di default (G), `DIRTYFB` a rettangoli su DRM ruotato + misure CPU reali (Home 5,1% di un core, 5,6 MB RSS) (H), auto-aggiornamento app da GitHub verificato SHA-256 + UI bilingue IT/EN (I), riepilogo partita + notifiche sperimentali in sola lettura spente di default (J), e supporto fino a 2 PC insieme con standby a 2 s (K). Specifica, stati e risultati delle prove in `docs/piano-lotti-G-K.md`.

**Lotto L (`v1.3.1`, 7 dicembre): completato su PC e WSL.** Temperatura e consumo CPU (`power_w`) letti in sola lettura dalla memoria condivisa `MAHMSharedMemory` di **MSI Afterburner**, rimozione completa del programma di supporto PawnIO (con pulizia dell'eventuale attività pianificata e cartella residua all'aggiornamento/disinstallazione), consumo CPU mostrato sulla board, codifica URI di `wpndatabase.db` e aggiornamento documentazione. Dettagli e checklist prove hardware in `docs/piano-v1.3.1.md`.

---

## 2. Hardware, cavi e rete

### 2.1 Board

| Componente | Dettaglio |
|---|---|
| Board | **STM32MP157F-DK2** (etichetta `DK32MP157F2`) |
| SoC | STM32MP157F: 2× Cortex-A7 fino a 800 MHz + 1× Cortex-M4 |
| RAM | 512 MB DDR3L (Linux ne vede **385 MB** [verificato]) |
| Display | 4" 480×800 MIPI-DSI nativo verticale, touch capacitivo. Usato **orizzontale 800×480** |
| Rete | Wi-Fi 2,4 GHz (niente 5 GHz) + BT LE, Ethernet 1 Gbit |
| Storage | Solo microSD (tutto il sistema sta sulla SD) |
| Pulsanti | `USER1`, `USER2`, `RESET`, `WAKE UP` sul lato lungo della board |

### 2.2 Connettori e uso a regime

| Connettore | Funzione | A regime |
|---|---|---|
| **CN6** (USB-C power) | Alimentazione 5 V / 3 A | **Unico cavo collegato** |
| **CN11** (micro-USB ST-LINK) | Console seriale Linux, 115200 8N1 (porta COM sul PC, era **COM12**) | Scollegato (serve per Wi-Fi e debug) |
| **CN7** (USB-C OTG) | Flash della SD in DFU; quando collegato, l'immagine ST crea anche una **rete USB** (board `192.168.7.1`) | Scollegato |
| **SW1** (BOOT0/BOOT2, retro) | ON/ON = boot da SD; OFF/OFF = flash via USB | **ON/ON** |

**Alimentazione:** consigliato un caricatore USB-C ↔ USB-C da 5 V / 3 A (va bene quello dell'iPhone). Con un cavo USB-A → C la board vede "500 mA" (LED rosso lampeggia 2 volte) e parte lo stesso, ma è al limite con schermo e Wi-Fi accesi.

### 2.3 Rete (fatti verificati il 2 dicembre)

| Cosa | Valore |
|---|---|
| Nome della board | `stm32mp1-42-83-91` |
| IP Wi-Fi della board | `192.168.1.135` (DHCP, potrebbe cambiare) — MAC `c4:ac:59:7f:73:a7` |
| PC fisso | `192.168.1.117` (Powerline/Ethernet) + `192.168.7.176` (rete USB, solo con CN7 collegato) |
| Porte | Board: TCP + UDP **7777** (dati + discovery). PC: IPC locale **18765** |
| SSH | `ssh root@192.168.1.135` (root senza password sullo Starter Package) |

### 2.4 Software della board (OpenSTLinux, fatti verificati)

- `/dev/fb0` **non esiste** (`CONFIG_DRM_FBDEV_EMULATION` non impostato): il firmware usa **DRM/KMS** su `/dev/dri/card0`.
- Unità Weston: `weston-graphical-session.service` (ora **disabilitata**), `weston-checkgpu.service` (abilitata, innocua).
- Per tornare a OpenSTLinux con Weston: `systemctl disable desk-panel.service && systemctl enable weston-graphical-session.service && reboot`.
- A riposo con Weston: RAM usata 153 MB, SoC 40 °C, carico 0,02.

### 2.5 PC monitorati

- **Fisso**: Windows 11 Pro, Ryzen 5 3600, RTX 2070, 16 GB RAM. Ci si gioca. MSI Afterburner (con RivaTuner) già installato (fornisce temperatura e consumo CPU via `MAHMSharedMemory` e FPS via `RTSSSharedMemoryV2`).
- **Portatile**: i5-13500H, RTX 4060 Laptop (secondario).
- Dalla `v1.3.1` non si usa nessun driver proprio lato PC (rimosso il programma di supporto PawnIO/.NET).

---

## 3. Architettura software attuale

```
PC Windows 11                                         STM32MP157F-DK2 (Buildroot / OpenSTLinux)
desk_panel_agent.exe (Rust)                           desk_panel (C11 + LVGL 9.2.2, statico ARM)
 ├─ collectors: CPU/RAM/rete/disco (sysinfo),          ├─ net_rx: server TCP :7777 (2 PC) + discovery UDP
 │  ping, ora locale, discovery UDP, shortcuts         ├─ protocol: parser JSON (robusto, testato)
 ├─ afterburner: temp/potenza CPU (MAHMSharedMemory)   ├─ pc_select: arbitrato puro multi-PC
 ├─ nvml: GPU NVIDIA                                   ├─ board_setup: setup Wi-Fi/SSH senza shell
 ├─ gaming: RTSSSharedMemoryV2 + riepilogo partita     ├─ ui_shell / ui_home: schermate, dock, dettaglio, Gaming
 ├─ media / audio: GSMTC + copertina / CoreAudio       ├─ ui_cover: decodifica JPEG copertina (TJpgDec)
 ├─ weather / notifications: Open-Meteo / wpndatabase  ├─ ui_theme: 6 palette × chiaro/scuro/auto
 ├─ updater: release GitHub verificate SHA-256         ├─ settings: desk_panel.cfg
 ├─ daemon: invio, OTA, comandi dalla board, IPC       ├─ drm_disp: DRM/KMS + rotazione + clip DIRTYFB
 ├─ tray: icona nella tray, sync Win+L/monitor         └─ main: avvio, touch, pulsanti, backlight
 └─ ui/: finestra impostazioni (egui, IT/EN)
```

### 3.1 Repository (`zChronoX/DeskPanel`)

```
assets/          banner e screenshot
docs/            questo documento
firmware/        C11 + LVGL (lib/lvgl = submodule v9.2.2), cmake/toolchain-mp157.cmake,
                 dist/desk_panel (binario ARM pronto), scripts/ (run_board.sh, setup_wifi.sh,
                 desk-panel.service), src/, tools/gen_assets.py (font + icone)
installer/       desk_panel.iss (Inno Setup 6 → DeskPanel_Setup.exe)
pc-agent/        Rust (src/, ui/), assets/ (icona, font)
scripts/         build-all.ps1, deploy-board.ps1, run-simulator.ps1
.github/         workflows/build.yml (build ARM + Windows, release automatica sui tag v*)
```

### 3.2 Protocollo (TCP :7777, una riga JSON per messaggio)

- **PC → board**, ogni 0,5 s (configurabile 0,5 / 1 / 2 s, oppure 2 s senza copertine/RTSS/processi/notifiche quando `standby: true`): `v`, `host`, `ts`, `tz_off`, `idle_s` (opzionale, secondi dall'ultimo input Windows), `token`, `cpu` (load, freq_mhz, `temp` opzionale, `power_w` opzionale in watt da MSI Afterburner, cores[]), `ram`, `gpu`, `net` (up/down, ping_ms), `disk`, `battery`, `media` (app, title, artist, playing, pos_s, dur_s, art_id, art_rgb, art_b64 solo al cambio, vol_id, vol), `weather`, `audio[]`, `shortcuts[]`, `gaming`, `gaming_summary` (opzionale, una volta a fine sessione ≥ 60 s con `id`), `notify` (opzionale, `id`, `app`, `title`, `body`, `kind`).
- **PC → board, comandi:** `set_board_cfg` (impostazioni, inclusi `gaming_summary` e `primary_pc`, accettati da entrambi i PC se collegati in 2; da `v1.3.1` non invia più `cpu_temp` e la board lo ignora se arriva da un agent `1.3.0`), `power_ctl` (standby / buio / risveglio), `fw_begin`/`fw_chunk`/`fw_commit` (OTA con SHA-256 e token obbligatorio); opzionali su Buildroot: `wifi_scan`, `set_wifi` (`ssid`, `psk`), `set_ssh` (`enabled`, `password` solo se `enabled`), accettati solo da `usb0` (con verifica interfaccia locale e subnet peer) oppure con token LAN valido (su OpenSTLinux rispondono `state:"unsupported"`).
- **Board → PC, comandi:** `board_state` (per-slot: impostazioni + campi multi-PC opzionali `standby`, `pc_count`, `active_pc`, `primary_pc`, `other_pc`, `other_pc_active`, `other_pc_gaming`; da `v1.3.1` non emette `cpu_temp` e l'agent `1.3.1` lo ignora se arriva da una board `1.3.0`), `board_diag` (per-slot, con campi opzionali `wifi_ip` e `ssh_enabled`), `media` (play_pause / next / prev, solo al PC attivo), `audio` (volume / muto per canale, solo al PC attivo), `shortcut` (ID dell'azione, solo al PC attivo), `open_web_config` (solo al PC attivo), `detail_open`/`detail_close` (solo al PC attivo), `error` (`code:"max_agents"` se si collega un 3° PC), `wifi_scan_result` (`nets[]`), `wifi_status` (`state`, `ip`/`reason`), `ssh_status` (`state`, `enabled`, `reason`), `fw_status`.
- **Multi-PC:** la board accetta fino a 2 connessioni TCP simultanee identificate da `host` (ciascuna con timeout di inattività 8 s); un eventuale 3° agent riceve l'errore `max_agents` e viene chiuso. Un solo agent (anche senza `idle_s`) continua a funzionare come prima.
- **Discovery:** il PC manda `DESKPANEL_DISCOVER_V1` in UDP broadcast sulla porta 7777; la board risponde con `{"discover":"desk_panel_mp157","host":...,"port":7777,"v":1}`.
- **Token LAN** opzionale (max 22 caratteri sicuri): se impostato, la board scarta i messaggi senza token.
- La board ritiene **morta la connessione dopo 8 s senza dati** (vedi sezione 6) e l'agent si ricollega da solo.

### 3.3 File di configurazione

- Board: `/home/root/desk_panel/desk_panel.cfg`.
- PC: `%APPDATA%\...\agent_config.json` (vedi `config_path()` in `pc-agent/src/config.rs`). Il file `agent_config.json` nella radice del repo è solo un esempio del simulatore.

### 3.4 Build

- **Windows** (`.\scripts\build-all.ps1`): simulatore Win32, agent Rust (`cargo build --release --manifest-path pc-agent\Cargo.toml`), installer.
- **ARM** (`build-all.ps1 -BuildArm`, in WSL Ubuntu 24.04): `arm-linux-gnueabihf-gcc` 13.3, statico, `-mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard`. Risultato: `firmware/dist/desk_panel`.
- **CI**: `.github/workflows/build.yml` compila tutto e pubblica la release quando si spinge un tag `v*`.

---

## 4. Procedure verificate

### 4.1 Scrivere la microSD (STM32CubeProgrammer 2.24.0, senza lettore)

1. SW1 su **OFF/OFF**, alimentazione su CN6, **cavo dati** da CN7 al PC. In Gestione dispositivi compare "STM32 Bootloader".
2. CubeProgrammer → USB → **Refresh** → **Connect**. Il log deve dire `DFU in HS Mode` (se dice "USB download gadget", la board non è stata resettata: togliere e rimettere l'alimentazione).
3. Aprire `images\stm32mp1\flashlayout_st-image-weston\optee\FlashLayout_sdcard_stm32mp157f-dk2-optee.tsv` (14 partizioni).
4. **Binaries path = `...\images\stm32mp1`** (non la cartella `optee`).
5. **Download**. Il flash completo dura qualche minuto (rootfs).
6. SW1 su **ON/ON**, riaccendere. Primo avvio circa 2 minuti.

| Errore | Causa | Soluzione |
|---|---|---|
| `File does not exist: ...\optee/arm-trusted-firmware/...` | Binaries path sbagliato | Binaries path = `images\stm32mp1` |
| `mmc device 0 not found` | La board non vede la SD | Scheda incompatibile: la **Kingston SDCA10 16 GB non funziona**, la **SanDisk 32 GB sì** |
| `unable to get the associate alternate setting of partition ID: 0xf1`; sullo schermo `Couldn't find part #2` / `dfu init failed` | Al primo giro la board scrive la nuova tabella GPT ma non la rilegge | Disconnect, togliere e rimettere l'alimentazione, Refresh, Connect (controllare `DFU in HS Mode`), Download di nuovo: al secondo giro va |

La SD **non va formattata** prima del flash.

### 4.2 Console seriale

VS Code con l'estensione Serial Monitor (PuTTY non è installato): porta COM12, 115200, **Line ending = New Line** (con `None` la board non riceve l'Invio). Login `root`.

### 4.3 Wi-Fi permanente e prima configurazione guidata via USB (`CN7`)

**Via app Windows (procedura guidata, consigliata su Buildroot `v1.3.0+`):**
1. Collega l'alimentazione su `CN6` e il cavo USB-C dati su `CN7`: Buildroot avvia la rete USB CDC-NCM (`usb0` su `192.168.7.1`, DHCP `192.168.7.100–199` senza gateway/DNS) e l'agent trova la board anche senza Wi-Fi configurato.
2. Quando la board collegata via USB non ha ancora un `wifi_ip`, l'app apre automaticamente la **procedura guidata in 5 passi** (sempre riapribile da *Board → Configura la board*):
   - scansione e selezione rete Wi-Fi 2,4 GHz (`wifi_scan` / `set_wifi` validati ed eseguiti senza shell);
   - generazione/salvataggio del **codice di sicurezza LAN**;
   - attivazione/disattivazione sicura di **SSH (Dropbear, spento di default su Buildroot pubblica)** impostando una password `root` dedicata (`set_ssh`, validata sul PC e scritta direttamente in hash SHA-512 in `/etc/shadow` sulla board);
   - verifica connessione Wi-Fi prima di scollegare `CN7`.
3. Per modificare in seguito l'accesso SSH (spegnere/accendere Dropbear o cambiare password), usa l'interruttore **Accesso SSH (sviluppatori)** nella pagina *Sistema* dell'app (richiede connessione USB oppure codice di sicurezza LAN configurato).

**Via console seriale (`CN11`, metodo manuale su OpenSTLinux o emergenza):**
```
/home/root/desk_panel/setup_wifi.sh "Powerline 1" "PASSWORD"
```
Lo script chiude eventuali `wpa_supplicant` avviati a mano, abilita `wpa_supplicant@wlan0` e configura DHCP con systemd-networkd. Durante il primo setup a mano era stato creato anche `/etc/systemd/network/51-wireless.network`: innocuo, si può cancellare.

### 4.4 Deploy del firmware e avvio automatico

```
.\scripts\deploy-board.ps1 192.168.1.135                          # solo copia (per test a mano)
.\scripts\deploy-board.ps1 192.168.1.135 -InstallService -StartNow   # copia + servizio + avvio
```
Lo script ferma il Desk Panel in esecuzione **prima** di copiare (prima falliva con `dest open ... Failure` perché il binario era in uso), si interrompe se la copia fallisce, e con `-InstallService` disattiva Weston all'avvio.

Test a mano sulla board: `/home/root/desk_panel/run_board.sh` (log atteso: `[drm] connettore ..., modalita' 480x800@...`, `[video] backend DRM/KMS`, `[video] pannello fisico 480x800 -> rotazione orizzontale 800x480 attiva`, poi `[touch]`, `[keys]`, `[net_rx]`). Opzione `--flip` se l'immagine è capovolta.

Diagnosi se non parte:
```
ssh root@192.168.1.135 "systemctl status desk-panel --no-pager -l"
ssh root@192.168.1.135 "journalctl -u desk-panel -b --no-pager | tail -40"
```

### 4.5 Agent sul PC durante lo sviluppo

```
cargo build --release --manifest-path pc-agent\Cargo.toml
.\pc-agent\target\release\desk_panel_agent.exe
```
Dal Lotto A l'exe nuovo sostituisce da solo un agent di versione o percorso diverso (il ping IPC riporta `version` ed `exe`). **Nota:** il documento lo dava per fatto il 2 dicembre, ma nel codice c'era solo il vecchio controllo `ui_gen`: è stato scritto davvero nel Lotto A. Per la versione installata con l'installer vecchio funziona lo stesso (non riporta la versione, quindi viene sempre sostituita); se non si chiude: `taskkill /IM desk_panel_agent.exe /F` una volta.

Log dell'agent (dal Lotto A): `%APPDATA%\DeskPanelMP157\agent.log` (errori dei thread, riavvii).

---

## 5. Design

Canvas di riferimento: artifact **"Desk Panel MP157 — layout"** (claude.ai). Contiene:
- **Board 800×480**: Home, Musica, Meteo, Shortcuts, Audio deck, Orologio ambient, Dock (chiaro e scuro) + **Gaming** (nuova, scuro e chiaro).
- **App PC**: Panoramica, Board, Aspetto, Schermo, Meteo, Azioni, Gaming, Sistema (chiaro) + Panoramica, Board, Azioni, Gaming (scuro). Componente unico `App.dc.html` con proprietà `page` e `dark`.

**Tutte le tavole sono approvate (3 dicembre)**, con queste correzioni:
- **Musica**: niente pulsante "Mi piace" (inutile con Spotify / YouTube Music / YouTube su Chrome). Niente selettore "Uscita" (cambio dispositivo audio: non scelto, vedi sezione 9).
- **Meteo**: le tessere Umidità, Vento, Pioggia, Alba · Tramonto devono avere **tutte la stessa dimensione** (nelle tavole umidità e vento erano più piccole).

### 5.1 Principi

- Liquid glass minimale, **un solo colore d'accento**, niente neon, niente gradienti decorativi, niente emoji.
- Etichette piccole maiuscole spaziate, numeri grandi e sottili, angoli molto arrotondati, dock a pillola, gauge ad arco, colore che cambia con lo stato (arancio sopra la soglia di temperatura).
- **Stesso layout in chiaro e scuro**, cambia solo la tavolozza.
- **Vetro finto**: sfondo statico pre-sfocato + pannelli semitrasparenti. Niente blur in tempo reale.
- Aree toccabili ≥ 44 px.
- App PC: stile **Apple + Material 3 (Pixel)**: impostazioni raggruppate in liste dentro card di vetro (come Impostazioni di iOS), menu laterale con voce attiva a pillola, interruttori e controlli segmentati in stile Material, tanto spazio.

### 5.2 Font (deciso 3 dicembre)

- **Google Sans Flex**, pesi **Light 300 / Regular 400 / Medium 500**, su **board e app PC**. Licenza SIL Open Font License 1.1 (uso libero, anche commerciale).
- **SF Pro di Apple non si può usare**: la licenza ne vieta l'uso fuori dalle piattaforme Apple.
- È un font **variabile**: LVGL (TinyTTF) ed egui vogliono file statici, quindi si generano le istanze 300/400/500 con `fontTools.varLib.instancer`. Mettere i TTF sorgente e `OFL.txt` nel repo (`assets/fonts/GoogleSansFlex/`).
- **[verificato, 3 dicembre]** Google Sans Flex ha le cifre tabulari: feature `tnum` con glifi `zero.tf`…`nine.tf` tutti larghi 1290 unità, stessi nomi di Inter. `gen_assets.py` li usa già (rimappa '0'..'9' sui `.tf` e controlla che le larghezze siano uguali). Assi del font variabile: `opsz` 1–144, `wdth` 25–151, `wght` 1–1000, `ROND` 0–100, `slnt` −10–0.
- **Pesi nell'app PC (rivisti il 4 dicembre, seconda prova):** egui disegna il testo più spesso di un browser, quindi un passo più leggero: **200** per numeri grandi e titoli di pagina; **300** per tutto il resto (titoli delle righe, menu, pulsanti, chip, descrizioni, campi di testo); **400** solo per "Desk Panel" nella barra laterale e per le etichette maiuscole da 11 px (es. COLLEGAMENTO). Il 500 resta nel programma ma non è usato.
- **Bordi (4 dicembre):** in tema scuro niente bordi sulle pillole (chip, pulsanti, campi, segmentati, riquadro "Board connessa", tessere Azioni) e bordo dei pannelli quasi invisibile, senza riflesso in alto; in tutte le modalità tolta la riga verticale tra menu laterale e pagina (separatore di `SidePanel`).
- **Font dell'app** (ExtraLight 200, Light 300, Regular 400, Medium 500) generati da `pc-agent/tools/gen_app_fonts.py` dal font variabile: tutti a opsz 18 (prima Regular e Medium erano a opsz 14, con tratti più spessi del 7–8%), cifre rimappate sui glifi tabulari (`zero.tf`…, egui non applica `tnum`), latino completo. La board usa ancora le istanze in `assets/fonts/GoogleSansFlex/` (aspetto già approvato sul pannello).

### 5.3 Token colore (board, tema Ghiaccio)

| Token | Chiaro | Scuro |
|---|---|---|
| `ink` | `#0E2236` | `#EAF2FB` |
| `mute` | `#526479` | `#97A9BF` |
| `glass` | `rgba(255,255,255,.58)` | `rgba(255,255,255,.07)` |
| `edge` | `rgba(255,255,255,.90)` | `rgba(255,255,255,.13)` |
| `line` | `rgba(14,34,54,.09)` | `rgba(255,255,255,.09)` |
| `acc` | `#0A6CF0` | `#4C9BFF` |
| `accSoft` | `rgba(10,108,240,.12)` | `rgba(76,155,255,.18)` |
| `warm` | `#A84A08` | `#FFA04D` |
| `ok` | `#16834F` | `#3DD68C` |
| `onAcc` | `#FFFFFF` | `#06121F` |
| Sfondo | radiali `#CDE5FA` / `#BCD9F5` su `#EDF5FC → #DDEBF8` (160°) | radiali `#173A63` / `#10304F` su `#08111F → #0B192C` |

Le 6 palette (Ghiaccio, Salvia, Ambra, Lavanda, Grafite, Borgogna) sono in `firmware/src/ui_theme.c` (`k_accents`). Accenti chiari: `#0A6CF0`, `#0E7C5B`, `#B85A08`, `#5842E3`, `#2B394A`, `#8C1D45`.

### 5.4 Forme

Pannelli raggio 22 px (board) / 24 px (app), bordo 1 px `edge`, ombra morbida. Gauge 120 px, arco 270°, tratto 9 px. Barre 6 px. Dock pillola 316×56. Etichette 11 px maiuscolo, spaziatura 0,08 em, peso 500. Numeri grandi peso 300.

---

## 6. Lavoro fatto il 2 dicembre (review + correzioni + messa in funzione)

Tutto questo è nei file ma **non ancora committato**.

### 6.1 Firmware (board)

| Problema | Correzione | Verifica |
|---|---|---|
| Un core sempre al 100%: `lv_delay_ms()` gira a vuoto perché il driver di LVGL 9.2 imposta il tick ma non la funzione di attesa | `lv_delay_set_cb()` con `nanosleep` (`main.c`) | [verificato in test] attesa di 990 ms: CPU da 981 ms a 2 ms. [verificato sulla board, 3 dicembre] 27% di un core sulla Home (prima 100%) |
| Il processo moriva per SIGPIPE quando il PC si disconnetteva mentre la board mandava un comando | `signal(SIGPIPE, SIG_IGN)` + `MSG_NOSIGNAL` (`main.c`, `net_rx.c`) | [verificato in test] 50 disconnessioni con RST senza crash (prima: morto alla prima) |
| Connessione "fantasma": PC in sospensione o Wi-Fi caduto → la board restava "connessa" con dati congelati | Dopo 8 s senza dati la board chiude la connessione | [verificato in test] connesso fino a 8 s, poi scollegato |
| Una `send()` bloccata verso un PC che non legge poteva congelare lo schermo | `SO_SNDTIMEO` 300 ms sul socket del client | Letto e compilato |
| `/dev/fb0` non esiste su OpenSTLinux 6.18 | Nuovo backend **DRM/KMS** `src/drm_disp.c` (solo ioctl del kernel, niente libdrm, binario statico), rotazione software come fbdev, `DIRTYFB` dopo ogni frame. `main.c` prova DRM, poi fbdev, altrimenti esce con errore chiaro | [verificato in test] ogni pixel nel punto giusto a 90° e 270°, ASan pulito. [verificato sulla board] funziona |
| Weston poteva ripartire dopo il Desk Panel all'avvio | Servizio con `After=weston-graphical-session.service`; il deploy disattiva Weston | [verificato sulla board] |
| Splash ST o un'altra istanza tenevano occupato il display → crash in loop | `run_board.sh` chiude lo splash (psplash) e le altre istanze, attende 1 s dopo Weston | [verificato sulla board] |
| `wpa_supplicant` avviato a mano in conflitto col servizio | `setup_wifi.sh` fa `killall wpa_supplicant` | [verificato sulla board] |

Altre verifiche: firmware compilato senza warning (x86 e ARM); parser JSON provato con 30.000 pacchetti corrotti sotto AddressSanitizer/UBSan senza errori; copertina decodificata con colori corretti.

### 6.2 Agent (PC)

| Problema | Correzione |
|---|---|
| Shortcut "app" aperti con `SW_HIDE` (finestre invisibili) | `SW_SHOWNORMAL` per app, URL e impostazioni |
| L'avvio dell'helper temperatura (finestra UAC) bloccava l'invio dei dati | Avvio in un thread separato; le letture si collegano da sole quando l'helper è pronto |
| L'helper restava attivo come amministratore se l'agent moriva | L'helper riceve `--parent-pid` e si chiude da solo |
| Su Intel l'helper poteva leggere un singolo core | Priorità ai sensori Tctl / Package |
| LibreHardwareMonitor 0.9.5 | Aggiornata a **0.9.6** (correzione per PawnIO 2.1) |
| **La discovery non trovava la board** (il PC ha due schede di rete, il broadcast usciva solo da quella con la rotta per internet) | Broadcast da **ogni** scheda di rete, con l'indirizzo di broadcast calcolato dalla maschera (`sysinfo::ip_networks`) |
| Se la ricerca fallisce, nessun ripiego | L'agent salva come destinazione l'ultima board trovata |
| Un exe nuovo non sostituiva l'agent già in esecuzione | **Non era nel codice** (trovato il 3 dicembre): scritto nel Lotto A. Il `ping` IPC riporta versione e percorso; versione o percorso diversi → il vecchio viene chiuso. Il nuovo riprova per 3 s ad aprire la porta IPC |
| Versione | `1.1.0` (Cargo.toml e Cargo.lock), come l'installer |

Verifiche: l'agent compila sul PC dell'utente [verificato]; la nuova discovery provata in un test contro il vero codice di rete della board [verificato]; collegamento reale PC ↔ board in Wi-Fi [verificato sulla board].

### 6.3 Script

- `deploy-board.ps1`: ferma il Desk Panel prima di copiare, si interrompe se `scp` fallisce, disattiva Weston con `-InstallService`, messaggio Wi-Fi corretto.

---

## 7. Problemi noti e osservazioni (2 dicembre)

- **Copertina sbagliata al cambio brano su YouTube**: l'agent legge la copertina una sola volta per brano, appena cambia il titolo. Chrome aggiorna prima il titolo e poi l'immagine, quindi l'agent prende quella vecchia o l'icona di Chrome e non riprova più. Anche il colore adattivo viene sbagliato (giallo dall'icona di Chrome). Codice: `pc-agent/src/media.rs`, `poll_once()`.
- **Artista "Waterflame - Topic"**: suffisso dei canali automatici di YouTube.
- **Titolo con l'artista ripetuto** ("Don Toliver - Lose My Mind" con artista "Don Toliver").
- **Copertine sgranate**: YouTube passa miniature piccole. L'agent usa già Lanczos3 per arrivare a 310 px, ma la risoluzione che manca non si può inventare.
- **Frequenza CPU fissa a 3600 MHz**: `sysinfo` su Windows riporta la frequenza base.
- **Board doppia nella lista** dell'app (Wi-Fi + USB) e campo Destinazione che restava su `127.0.0.1:7778`.
- **UAC a ogni avvio** quando la temperatura CPU è attiva.
- **Città del meteo salvata solo per nome** (rischio omonimi), **disco letto solo da `PhysicalDrive0`**.
- Firmware: il token LAN viene letto dal thread di rete mentre il thread UI può cambiarlo (race), e le stringhe nei comandi board → PC non sono protette per JSON.
- `firmware/tools/gen_assets.py` cerca i font in una cartella temporanea del PC (`C:\Users\Giovanni\.gemini\antigravity\...\scratch\Inter-4.1.zip`): su un altro PC non funziona.
- Tema scuro sul pannello reale: il blu appare più saturo del blu notte delle tavole. Da confrontare.
- Logo ST: all'avvio compaiono il logo di U-Boot e lo splash di ST (psplash).

---

### 7.1 Revisione del 4 dicembre (codice dei lotti A–F)

Tutti i punti A1–A11, B1–B8, C1–C6, D, E, F risultano presenti nel codice. Il firmware compila senza warning (`gcc -Wall -Wextra`, x86). Il font incorporato nel firmware è davvero Google Sans Flex (i nomi `inter_*` in `inter_fonts_data.c` sono solo rimasti dal vecchio font) e copre tutti i caratteri usati (`à ì À × − — · °`). Osservazioni e decisioni dell'utente (4 dicembre): **corrette** tutte, tranne la dock, che era un falso allarme.

- **Immagine Buildroot con il Wi-Fi dentro da non pubblicare**: compilata con `-WifiSsid/-WifiPsk` contiene la chiave della rete di casa. **Corretto:** in quel caso lo zip si chiama `DeskPanel-MP157-Buildroot-v1.2.0-PRIVATA-wifi.zip` e lo script stampa un avviso; lo zip del 4 dicembre è stato rinominato così. Per la release: ricompilare **senza** quei parametri. **Trovato in verifica:** la prima build senza Wi-Fi conteneva ancora il file della build precedente (Buildroot riusa `output/target`); ora `post-build.sh` lo cancella quando SSID e password non sono passati [verificato in test].
- **OTA senza token**: con il token LAN vuoto (predefinito) chiunque sulla rete di casa può installare un binario che gira come root. La verifica SHA-256 controlla solo che il file arrivi intero, non chi lo manda. Rischio pari a quello di SSH root senza password (Dropbear `-B`), quindi accettabile in una rete di casa; **Corretto:** la board rifiuta l'OTA se il token LAN (nell'app: "Codice di sicurezza", pagina Sistema) è vuoto o diverso; l'agent non parte nemmeno e la pagina Board mostra "Serve il codice". Il firmware già sulla board accetta ancora l'OTA senza token finché non viene aggiornato.
- **Interfaccia nella pagina Board**: `dp_net_rx_get_local_endpoint()` (`net_rx.c`) indovina l'interfaccia dall'IP: con il cavo Ethernet in `192.168.1.x` mostra `wlan0`. Inoltre legge `g_local_ip` fuori dal lock (race minima). **Corretto:** alla connessione la board cerca con `getifaddrs()` l'interfaccia che ha l'IP locale (provato: `127.0.0.1` → `lo`) e la copia sotto lock; l'app mostra Wi-Fi / Ethernet / USB (`active_link_label()`, con test).
- **Log senza limite su Buildroot**: `S20desk-panel` scrive in `/var/log/desk_panel.log`, che su Buildroot sta in RAM (`/var/log` → `/tmp`), senza rotazione. **Corretto:** `S20desk-panel` manda l'output a syslog (`logger -t desk_panel` tramite una FIFO), che ruota `/var/log/messages` a 200 KB. Lettura: `grep desk_panel /var/log/messages`.
- **Licenza del font**: l'installer distribuisce Google Sans Flex dentro l'agent ma non include `OFL.txt` (la licenza OFL chiede che accompagni il font). **Corretto:** l'installer copia `licenses\GoogleSansFlex-OFL.txt`, l'immagine Buildroot `/home/root/desk_panel/licenses/GoogleSansFlex-OFL.txt` (il post-build si ferma se manca).
- **Dock**: 7 icone, larga 366 px invece dei 316 della tavola (approvata con 6 icone). Il "margine 8 / 10 px" era un **errore di revisione**: LVGL posiziona i figli dentro bordo (1 px) + padding, quindi i margini sono 8 px per lato e 3 px sopra e sotto. Nessuna modifica, solo il commento nel codice.

## 8. Piano di lavoro (approvato il 3 dicembre)

Ordine: **Lotto 0 → A → B → C → D → E**, poi **F (Buildroot)**. Ogni lotto finisce con le verifiche della sezione 10. Le modifiche al protocollo vanno fatte **insieme** su agent e firmware, mantenendo la compatibilità (campi nuovi opzionali, la board ignora quelli che non conosce).

### Lotto 0 — Base

1. Commit dello stato attuale (correzioni del 2 dicembre) prima di qualsiasi altra modifica, **fatto dall'utente**. Messaggio proposto: `fix: review 2/12 — DRM/KMS, SIGPIPE, connessione fantasma, discovery multi-scheda, helper PawnIO`.
2. ~~Misurare la CPU della board~~ **Fatto il 3 dicembre**: 27,1% di un core (media di 10 s da `/proc/<pid>/stat`, Home, agent collegato a 0,5 s), coerente con `TIME+` (11:39 in 44 min di uptime ≈ 26%). VmRSS 6 MB, 4 thread, `free -m` 114 MB usati / 271 disponibili, SoC 40,3 °C, load average 0,30.

### Lotto A — Correzioni tecniche

| # | Cosa | Dove | Note |
|---|---|---|---|
| A1 | **Copertina al cambio brano**: per ~6 s dopo il cambio, rileggere la copertina a ogni ciclo; se i byte cambiano (hash), rielaborarla e mandare un nuovo `art_id`. Ignorare una copertina identica a quella del brano precedente | `media.rs` | Corregge anche il colore adattivo |
| A2 | **Pulizia metadati**: togliere `" - Topic"` dall'artista; togliere il prefisso `"Artista - "` / `"Artista – "` dal titolo quando coincide con l'artista (senza distinguere maiuscole) | `media.rs` | |
| A3 | **Board unica nella lista**: raggruppare le risposte della discovery per `host`; mostrare il percorso attivo e quelli di riserva (Wi-Fi / USB) | `collectors.rs`, `ui/` | Come nella tavola Panoramica |
| A4 | **Campo Destinazione** che mostra il valore reale (board attiva / ultima salvata) | `ui/mod.rs` | |
| A5 | **Niente UAC a ogni avvio**: alla prima attivazione della temperatura CPU, una sola richiesta di amministratore crea un'attività pianificata con privilegi elevati (es. `DeskPanel CPU Temp`); poi l'agent la avvia con `schtasks /run` senza UAC. Disattivando la funzione, l'attività resta ma non viene avviata | `collectors.rs`, `config.rs` | L'helper continua a chiudersi da solo se l'agent muore |
| A6 | **Meteo per coordinate**: salvare nome, regione, paese, latitudine e longitudine scelti; le previsioni usano le coordinate. Migrare la configurazione vecchia (solo nome) con una ricerca al primo avvio | `weather.rs`, `config.rs` | Tavola Meteo dell'app |
| A7 | **Dischi**: sommare I/O di tutti i dischi fisici (`PhysicalDrive0..N`); la percentuale di spazio resta quella di C: | `collectors.rs` | |
| A8 | **Frequenza CPU reale**: `frequenza base × "% Processor Performance"` (contatore PDH `\Processor Information(_Total)\% Processor Performance`, lo stesso metodo di Gestione attività), senza privilegi | `collectors.rs` | Con PawnIO attivo si può usare il clock letto da LHM |
| A9 | **Firmware: token** passato al thread di rete con un setter protetto dal lock; **escape JSON** delle stringhe nei comandi board → PC | `net_rx.c`, `ui_shell.c` | |
| A10 | `gen_assets.py`: leggere i font dal repo (`assets/fonts/...`), mai da cartelle temporanee | `firmware/tools/` | Serve anche per il cambio font |
| A11 | (bassa priorità) Thread di lavoro dell'agent più robusti: oggi `panic = "abort"` chiude tutto l'agent per un errore in un thread qualsiasi | `Cargo.toml`, thread | Valutare `catch_unwind` per media/audio/meteo |

**Stato Lotto A (3 dicembre): codice completato.** Cosa è stato fatto:
- A1/A2: nuovo modulo `media_meta.rs` (senza dipendenze Windows). Al cambio brano la copertina mostrata non viene cancellata: per 6 s si rilegge a ogni ciclo, poi ogni 3 s; i byte vengono confrontati con un hash e rielaborati solo se cambiano (nuovo `art_id`). Stesso album = nessun cambio. Se nei 6 s non arriva nessuna immagine, la copertina vecchia viene tolta. Artista senza `" - Topic"`, titolo senza il prefisso `"Artista - "`.
- A3: nuovo modulo `discovery_logic.rs`: le risposte della ricerca sono raggruppate per nome host; ogni board ha una strada principale (`ip`, `link` = lan / usb / local) e le strade di riserva (`alt`). L'agent prova la principale, poi le riserve, poi l'ultima destinazione salvata.
- A4: con la ricerca automatica il campo Destinazione mostra la board collegata (o l'ultima trovata) e si aggiorna da solo.
- A5: attività pianificata **"DeskPanel CPU Temp"** senza trigger, con privilegi elevati e nascosta. Alla prima attivazione **una sola UAC** copia l'helper in `C:\Program Files\DeskPanelMP157\cpu-temp-helper` (cartella scrivibile solo dagli amministratori: se l'attività puntasse alla cartella dell'agent, scrivibile dall'utente, qualsiasi programma potrebbe sostituire l'exe e ottenere i privilegi senza UAC) e registra l'attività; poi `schtasks /run`, senza UAC. Il PID dell'agent passa all'helper con `--parent-pid-file` (`%APPDATA%\DeskPanelMP157\agent.pid`). Se l'helper installato cambia (nuova versione), una nuova UAC rifà la copia. L'helper è ora `WinExe` (nessuna console). L'installer, in disinstallazione, rimuove attività e cartella (UAC solo se l'attività esiste).
- A6: configurazione con `city_admin1`, `city_country`, `city_lat`, `city_lon`; previsioni per coordinate. Configurazione vecchia (solo nome) o comando `set_city` dalla board: ricerca del nome, poi le coordinate vengono salvate.
- A7: I/O sommato su tutti i dischi fisici (`PhysicalDrive0..15`, elenco riletto ogni minuto).
- A8: frequenza = base × `\Processor Information(_Total)\% Processor Performance` (PDH, senza privilegi).
- A9: il thread di rete usa una sua copia del token (`dp_net_rx_set_token()`, sotto lock); tutte le stringhe dei comandi board → PC passano da `dp_json_escape()`. **Trovato e corretto anche** un abort in chiusura (`dp_net_rx_stop()` chiudeva i socket mentre il thread li usava: `select()` su fd −1); `g_running` ora è atomico.
- A10: `gen_assets.py` legge i font da `assets/fonts/` (aggiunti Inter Light/Regular/Medium 4.1 + licenza).
- A11: `panic = "unwind"`; i thread media, audio, meteo, ping, IPC e invio sono riavviati dopo un errore (`supervise.rs`); i lock non vanno più in panico se "avvelenati"; ogni panic finisce in `agent.log`.

Verifiche eseguite:
- [verificato sul PC] agent: `cargo build --release --locked` e `cargo test --locked` (13/13 test passati), **0 errori, 0 warning**.
- [verificato sul PC] helper .NET: `dotnet build -c Release --no-restore`, **0 errori, 0 avvisi**.
- [verificato sul PC] firmware simulatore Win32 (`cmake --build firmware/build`): **0 errori, 0 warning**.
- [verificato in cloud] firmware ARM statico (`firmware/dist/desk_panel`), fuzzing `dp_json_escape`, ThreadSanitizer su token, rigenerazione font da repo.

Da provare sulla board/PC reale: copertina e metadati su YouTube/Spotify; lista board con CN7 collegato; campo Destinazione; prima attivazione temperatura CPU (una UAC), poi riavvio dell'agent (nessuna UAC); meteo per una città omonima; frequenza CPU che varia; I/O disco con più dischi; firmware sulla board.

### Lotto B — Rifiniture della board

| # | Cosa | Note |
|---|---|---|
| B1 | **Font Google Sans Flex** Light/Regular/Medium su board (e app, lotto D) | Sezione 5.2, verificare `tnum` |
| B2 | **Audio deck**: mostrare solo i canali attivi (Master + app con audio), niente "LIBERO"; pulsante muto con **icona altoparlante** (barrata quando muto) al posto di "ON" | Larghezze dei canali adattive |
| B3 | **Shortcuts**: icona in ogni tessera (set di ~16 icone A8: web, chat, musica, video, codice, microfono, screenshot, lucchetto, play, cartella, gioco, impostazioni...); etichetta categoria più discreta. L'icona si sceglie nell'app | Tavola Azioni |
| B4 | **Meteo dettagliato** come nella tavola: temperatura, condizione, percepita, min/max; **4 tessere della stessa dimensione** (Umidità, Vento con direzione, Pioggia %, Alba · Tramonto); **prossime ore**; prossimi 5 giorni con probabilità di pioggia | Nuovi campi da Open-Meteo nel protocollo (`feels`, `wind_dir`, `precip_pct`, `sunrise`, `sunset`, `hourly[]`) |
| B5 | **Musica**: niente "Mi piace", niente "Uscita". Seek: vedi C3 | |
| B6 | **Copertine piccole**: se la miniatura è sotto ~200 px, ingrandimento più morbido e qualità JPEG non sotto 70 per evitare blocchi | Lato agent (`media.rs`) |
| B7 | **Tema scuro**: confrontare il blu sul pannello reale con le tavole e correggere i valori dello sfondo se serve | Foto prima/dopo |
| B8 | **Togliere il logo ST** su OpenSTLinux: individuare e disattivare le unità splash (`systemctl list-unit-files \| grep -i splash`), controllare in `/boot` le immagini di splash di U-Boot (`splash*.bmp`) e rinominarle `.bak`, valutare `logo.nologo` nella riga di comando del kernel (file extlinux in `/boot`). **Ogni passo reversibile** e verificato sulla board prima del successivo | Rimozione completa con Buildroot (lotto F) |

**Stato Lotto B (3 dicembre): codice completato.** Cosa è stato fatto:
- B1: `GoogleSansFlex-Variable.ttf` + `OFL.txt` aggiunti in `assets/fonts/GoogleSansFlex/`; generate le istanze statiche 300/400/500 (`tnum` verificato) in `assets/fonts/` e `pc-agent/assets/fonts/`, rimosso `assets/fonts/Inter/`; aggiunti `num_64` e `num_96` in `ui_theme.h/c` e rigenerati 49 simboli A8 (`ic_sc_*`, `ic_wx_*`, `ic_arrow_*`).
- B2: nomi canali Title-Case e filtro `system` inattivo in `audio.rs`; Audio deck con larghezze adattive (1..6 canali senza "LIBERO"), fader verticali a pillola con `%`/`Muto`, pulsanti muto con icona altoparlante.
- B3: aggiunti campi `icon` e `active` agli shortcut (`config.rs`, `collectors.rs`, `protocol.h/c`); griglia Shortcuts ridisegnata con badge `42×42`, icone vettoriali A8 e pillola `Modifica`.
- B4: campi estesi Open-Meteo (`feels`, `wind_dir`, `precip_pct`, `sunrise`, `sunset`, `hourly[]`); schermata Meteo ridisegnata con 4 tessere identiche `125×78`, 7 fasce `PROSSIME ORE` e 5 giorni con barre e pioggia %.
- B5/B6: Musica a 2 card (`188×188` copertina) senza "Mi piace" né "Uscita"; upscaling morbido (`CatmullRom + blur(0.5)`) per copertine `< 200 px` con qualità JPEG `>= 70` (`60` solo come ripiego oltre `30 KB`).
- B7: radiali blu notte approfonditi nel tema scuro; Orologio Ambient aggiornato con riepilogo laterale (`METEO`, `IN ASCOLTO`, `PC`) e icone freccia A8 al posto di caratteri Unicode mancanti.
- B8: script reversibile `firmware/scripts/toggle_st_splash.sh` (`hide` / `restore` per psplash, `splash*.bmp` e `logo.nologo` in extlinux) integrato con `-HideStSplash` in `scripts/deploy-board.ps1`.

Verifiche eseguite:
- [verificato sul PC] `cargo test --locked` (15/15 test passati) e `cargo build --release --locked`, **0 warning**.
- [verificato sul PC] simulatore Win32 (`cmake --build firmware/build`): **0 warning**, 0 warning LVGL in `--demo --dump-screenshots` e 6 schermate ispezionate visivamente.
- [verificato in WSL] binario ARM statico `firmware/dist/desk_panel` (`1,2 MB`, `327/327`), **0 warning**.

Da provare sulla board/PC reale: confronto visivo tema scuro e meteo/audio/musica dal vivo sulla STM32MP157F-DK2; esecuzione di `deploy-board.ps1 -HideStSplash` (o `toggle_st_splash.sh hide` via seriale/SSH).

### Lotto C — Nuove feature

| # | Feature | Specifica |
|---|---|---|
| C1 | **Schermata Gaming + FPS** (priorità) | Agent: legge la memoria condivisa di **RivaTuner Statistics Server** (`RTSSSharedMemoryV2`, solo lettura, niente amministratore; struttura dall'header SDK di RTSS, da verificare sulla versione installata). Trova la voce del processo in primo piano (`GetForegroundWindow` → PID). Manda un blocco `gaming` con: `fps` istantanei, `fps_avg` (finestra 5 s / 30 s / sessione), `fps_low1` (1% low dai frametime), `frametime_ms`, nome del gioco (nome dell'exe pulito), durata della sessione. Senza RTSS: `gaming` senza FPS, la schermata mostra comunque CPU/GPU. **Board**: schermata come nella tavola Gaming; si apre **da sola** quando un gioco è in primo piano da qualche secondo (impostazione) e torna alla schermata precedente quando il gioco si chiude; grafico frametime degli ultimi 60 s tenuto dalla board |
| C2 | **Muto microfono** | Nuova azione di sistema `mic_mute` (CoreAudio, microfono predefinito, `IAudioEndpointVolume::SetMute`). La tessera mostra lo stato (accesa quando il microfono è muto). `USER1` resta muto Master; nelle impostazioni della board un'opzione per scegliere `USER1` = muto Master / muto microfono |
| C3 | **Seek** sulla barra del brano | Tocco o trascinamento sulla barra della schermata Musica → comando `media` con `action: "seek", pos_s` → `TryChangePlaybackPositionAsync` |
| C4 | **Modalità notte a orario** | Impostazioni: attiva, inizio, fine, luminosità di notte. Durante la notte: tema scuro (con tema "Automatico"), luminosità ridotta, orologio ambient dopo inattività. Usa l'ora locale sincronizzata dal PC |
| C5 | **Processi** | Tocco sul gauge/card CPU in Home → vista dettaglio esistente + **i 5 processi che usano più CPU**. Stesso schema sulla GPU con i processi che usano più VRAM (NVML). Per restare leggero l'agent raccoglie i processi **solo mentre la vista è aperta** (la board manda `detail_open` / `detail_close`) |
| C6 | **Pagina Board nell'app PC** | La board manda ogni 5 s `board_diag`: CPU, temperatura SoC, RAM usata/totale, uptime, versione firmware, IP, interfaccia, segnale Wi-Fi. Azioni dal PC: riavvia pannello, riavvia board (comandi `power_ctl`). **Installa firmware** (invio del binario incluso nell'app, verifica sha256, sostituzione, riavvio): ultimo punto del lotto, si può rimandare se troppo complesso |

**Stato Lotto C (4 dicembre): codice completato.** Cosa è stato fatto:
- C1: nuovo modulo `pc-agent/src/gaming.rs` (lettura sola memoria `RTSSSharedMemoryV2`, rilevamento gioco in primo piano con debounce 2,5 s / 3,5 s, media FPS configurabile `5 s` / `30 s` / `Sessione`, `1% low`, `frametime_ms`, fallback senza RTSS); schermata `DP_SCREEN_GAMING` su board (`ui_shell.c`) nel ciclo swipe a 6 schermate (dock visibile senza pillola attiva), apertura/chiusura automatica e grafico frametime 60 s.
- C2: `is_mic_muted()` / `toggle_mic_mute()` in `audio.rs`, azione `mic_mute` in `collectors.rs` (predefinita su `sc_6`, tessera illuminata quando muto) e opzione `Tasto USER1` (`Master` / `Mic.`) in impostazioni board e PC (`user1_mic`).
- C3: barra avanzamento Musica trasformata in `lv_slider` interattivo (`on_music_seek_cb`, blocco 900 ms) → `media` `action:"seek", pos_s` → `TryChangePlaybackPositionAsync` (`media.rs`).
- C4: tema `Automatico` (`theme_mode = 2`) e Modalità notte a orario (`night_enabled`, `night_start_min`, `night_end_min`, `night_brightness`, luminosità piena in gioco `gaming_full_bright`, StandBy dopo 5 min in assenza di regola diversa).
- C5: richiesta su domanda `detail_open` / `detail_close`; Top 5 processi CPU (`collectors.rs`) e VRAM NVIDIA (`nvml.rs`, `nvmlDeviceGetGraphicsRunningProcesses_v3`/`_v2`) nella metà inferiore della card destra del dettaglio CPU/GPU.
- C6: telemetria `board_diag` ogni 5 s dalla board (`settings.c`, `net_rx.c`), azioni `restart_panel` e `reboot_board` su `power_ctl`, e OTA completo su TCP `:7777` con SHA-256 FIPS 180-4 (`pc-agent/src/fw_ota.rs`, `firmware/src/fw_ota.c`).

Verifiche eseguite:
- [verificato sul PC] `cargo test --locked` (20/20 test passati incl. parser `RTSSSharedMemoryV2` sintetico, `1% low` e vettore SHA-256 NIST) e `cargo build --release --locked`, **0 warning**.
- [verificato sul PC] `dotnet build cpu_temp_helper.csproj -c Release --no-restore`, **0 errori, 0 avvisi**.
- [verificato sul PC] simulatore Win32 (`cmake --build firmware/build`): **0 warning**, screenshot Gaming (scuro/chiaro), Dettaglio CPU/GPU con Top 5 processi e Impostazioni generati in `--demo` e ispezionati visivamente.
- [verificato in WSL] binario ARM statico `firmware/dist/desk_panel` (`1,2 MB`), **0 warning**.

Da provare sulla board/PC reale: FPS in gioco reale con RivaTuner, muto microfono / `USER1`, trascinamento seek su Spotify/Chrome, modalità notte a orario, processi CPU/GPU reali nel dettaglio e installazione OTA firmware.

### Lotto D — Redesign dell'app PC

Implementare le tavole approvate (sezione 5) in egui: 8 pagine (Panoramica, Board, Aspetto, Schermo, Meteo, Azioni, Gaming, Sistema), chiaro e scuro, font Google Sans Flex 300/400/500, finestra predefinita 1120×720 (minimo circa 960×640).

Componenti da costruire una volta e riusare: card di vetro con lista raggruppata (righe titolo + descrizione + controllo, divisori interni), interruttore Material 3, controllo segmentato, slider, campo di testo, pulsante pieno / tonale / testo, chip di stato, voce di menu laterale con pillola, tessera metrica con sparkline, mini anteprima della board.

Nuove opzioni rispetto a oggi: tema **Automatico** (segue la modalità notte), modalità notte (C4), media FPS e apertura automatica Gaming (C1), icone degli shortcut (B3), meteo per coordinate (A6), pagina Board (C6).

Sparisce lo sfondo arcobaleno attuale.

**Stato Lotto D (4 dicembre): codice completato.** Cosa è stato fatto:
- Rimossi `pc-agent/assets/fonts/Inter-*.ttf`; l'app desktop usa esclusivamente `GoogleSansFlex-{Light,Regular,Medium}.ttf` (pesi 300/400/500 con `tnum`).
- Nuovi moduli `pc-agent/src/ui/theme.rs` (palette *Liquid Glass* Chiara/Scura calibrata su azzurro ghiaccio / blu notte profondo senza sfondo arcobaleno, componente `glass_card`, `group_row` con a capo anti-sovrapposizione, switch/pulsanti/slider/segmentati Material 3, chip di stato e `draw_board_mini_preview`) e `pc-agent/src/ui/icons.rs` (icone vettoriali per sidebar, 16 icone shortcut, luna/sole, ricerca, frecce rete e sparkline).
- `pc-agent/src/ui/mod.rs`: finestra predefinita `1120×720` (minimo `960×640`), rilevamento automatico tema chiaro/scuro di Windows dal Registro, modalità `--demo --dump-ui` e 8 pagine (`Panoramica`, `Board`, `Aspetto`, `Schermo`, `Meteo`, `Azioni`, `Gaming`, `Sistema`) con controlli per tutte le funzioni dei Lotti A–C.

Verifiche eseguite:
- [verificato sul PC] `cargo test --locked --manifest-path pc-agent/Cargo.toml` (20/20 test passati) e `cargo build --release --locked --manifest-path pc-agent/Cargo.toml`, **0 errori, 0 warning**.
- [verificato sul PC] generati con `--dump-ui --demo` gli screenshot di tutte le 8 pagine in tema Chiaro e delle schermate chiave in tema Scuro, ispezionati visivamente (allineamento, pesi tipografici, nessuna sovrapposizione testo/controlli, nessuna glifo mancante).

Da provare sul PC reale: tema automatico dal Registro Windows, ricerca località Open-Meteo, modifica live e test dei pulsanti/slider/shortcut con board connessa, e avvio OTA dalla pagina `Board`.

### Lotto E — Release

1. Aggiornare README (font, schermate nuove, To Do) e screenshot in `assets/`.
2. Versione unica per agent, firmware, installer (proposta: **1.2.0**, perché 1.1.0 non è mai stato pubblicato ma esiste già in vari file: decidere con l'utente).
3. `build-all.ps1 -BuildArm`, prova completa (sezione 10), deploy sulla board, prova con l'installer su Windows.
4. Commit per lotto (`A → E`, script sotto), tag `v1.2.0` e push: la CI pubblica la release.

**Stato Lotto E (4 dicembre): codice, asset e pacchetto `v1.2.0` completati.** Cosa è stato fatto:
- Versione unificata a **`1.2.0`** in `firmware/src/settings.h`, `pc-agent/Cargo.toml` (`Cargo.lock`), `installer/desk_panel.iss` e nei dialoghi UI.
- `installer/desk_panel.iss` ora include `firmware/dist/desk_panel` dentro `{app}\firmware\desk_panel` per consentire l'aggiornamento firmware OTA direttamente dall'app installata.
- `scripts/build-all.ps1` corretto per PowerShell 5.1 (conversione path WSL, build ARM `-BuildArm` prima di Inno Setup, controllo `$LASTEXITCODE`, chiusura agent bloccante).
- `.github/workflows/build.yml` aggiornato: `windows-suite` esegue i test Rust `--locked`, dipende da `firmware-arm-mp157` e integra il binario ARM in `firmware/dist/desk_panel` prima di generare `DeskPanel_Setup.exe`.
- Rigenerati tutti i PNG ufficiali in `assets/` (`preview-home-light.png`, `preview-music-dark.png`, `preview-cpu-detail.png`, `preview-gpu-detail.png`, `preview-gaming-dark.png`, `preview-settings-board.png`, `preview-desktop-app.png`), aggiornato `assets/logo-banner.svg` su *Google Sans Flex* e aggiornato `README.md` per la `v1.2.0` (inclusa dock firmware a 7 icone con *Gamepad* per Gaming e ciclo swipe completo a 7 schermate incl. *Orologio Ambient*).

Verifiche eseguite:
- [verificato in WSL] build pulita ARM Cortex-A7 statico (`firmware/dist/desk_panel`, ELF 32-bit ARM stripped, `1,2 MB`), **0 errori, 0 warning**.
- [verificato sul PC] simulatore Win32 (`cmake --build firmware/build --clean-first`), **0 errori, 0 warning**.
- [verificato sul PC] helper .NET 8 (`dotnet build cpu_temp_helper.csproj -c Release --no-restore`), **0 errori, 0 avvisi**.
- [verificato sul PC] `cargo test --locked --manifest-path pc-agent/Cargo.toml` (**20/20** test passati) e `cargo build --release --locked --manifest-path pc-agent/Cargo.toml`, **0 errori, 0 warning**.
- [verificato sul PC] installer Inno Setup 6 (`installer/DeskPanel_Setup.exe`, `7.745.912` byte) generato con successo includendo agent `1.2.0`, helper PawnIO e `firmware/desk_panel`.
- [verificato sulla board reale, 4 dicembre] STM32MP157F-DK2 (Linux 6.18.37): `desk_panel` `18,0%` CPU in `top -d 3` (media `9,8%` su 8 min di `desk-panel.service`: `47,26 s` CPU, picco `4,7 MB`), `5,3 MB` RSS, RAM sistema `117/385 MB` (`268 MB` disponibili), SoC `39,3 °C` — ampiamente dentro il budget della sezione 10 (`< 30%` CPU, `< 50 MB` RAM).

#### Procedura di commit per lotto (Lotti A → F)

Dopo aver eseguito le verifiche dal vivo sotto, puoi trasformare le istantanee salvate (lotti A..E) più il Lotto F (Buildroot) in **6 commit ordinati** partendo da `1c31eea` con questo script PowerShell (tutti i commit usano esclusivamente il tuo autore git):

```powershell
# Eseguire nella root della repository dopo la verifica dal vivo
$base = git rev-parse HEAD
if ($base -notlike "1c31eea*") { throw "Atteso HEAD=1c31eea, trovato $base" }

$cA = git commit-tree a9b9b85b0180538302e81808fba5475ac94d5202 -p $base -m "lotto A: stabilità copertine, discovery unica, helper UAC singolo, meteo coordinate e parser"
$cB = git commit-tree b3d0754917015553afb70dd5750a9fc60aa34940 -p $cA   -m "lotto B: Google Sans Flex, Audio deck adattivo, Shortcuts con icone, Meteo dettagliato, Musica e rimozione splash ST"
$cC = git commit-tree f791c3a5a433aa6757c896252b27f9d9d8684e65 -p $cB   -m "lotto C: schermata Gaming RTSS, muto microfono, seek musica, modalità notte, top processi e pagina Board OTA"
$cD = git commit-tree bb5d94da94b17d8883d05b920e22aa57b406493e -p $cC   -m "lotto D: redesign app Windows 8 pagine Liquid Glass + Material 3 con Google Sans Flex"
$cE = git commit-tree 29617e4b5bb9359046d7072ede15d31041964fe4 -p $cD   -m "lotto E: release v1.2.0, README, preview assets, CI OTA bundle e installer"

git update-ref refs/heads/main $cE
git reset --mixed $cE
git add -A
git commit -m "lotto F: immagine Buildroot STM32MP157F-DK2, Wi-Fi brcmfmac a moduli, OTA con codice di sicurezza, pesi font app e rifiniture"

# Facoltativo per pubblicare la release completa su GitHub:
# git push origin main
# git tag -a v1.2.0 -m "Desk Panel MP157 v1.2.0"
# git push origin v1.2.0
# La CI (.github/workflows/build.yml) crea da sola la release con installer e firmware ARM.
# Quando la CI ha finito, si aggiunge lo zip Buildroot (compilato SENZA -WifiSsid/-WifiPsk, sezione 7.1):
# gh release upload v1.2.0 buildroot/dist/DeskPanel-MP157-Buildroot-v1.2.0.zip
```

#### Checklist di verifica dal vivo (PC Windows + STM32MP157F-DK2)

1. **Test installer e app Windows `v1.2.0`**:
   - Esegui `installer\DeskPanel_Setup.exe`, apri **Desk Panel MP157** dalla System Tray e verifica le 8 pagine in tema Chiaro e Scuro.
   - Verifica `Meteo` (ricerca città omonime e salvataggio coordinate), `Sistema` → attiva *Temperatura CPU (PawnIO)* (1 solo prompt UAC alla creazione di `DeskPanel CPU Temp`, zero UAC al riavvio successivo) e `Gaming` con un gioco reale + **RivaTuner Statistics Server** attivo.
2. **Deploy e prova completa sulla STM32MP157F-DK2**:
   ```powershell
   .\scripts\deploy-board.ps1 <IP_BOARD> -InstallService -HideStSplash -StartNow
   ```
   - Controlla sulla board reale: avvio automatico con sola alimentazione su `CN6`, collegamento UDP auto-discovery (`192.168.x.x` + eventuale fallback USB `CN7`), tutte le 7 schermate swipe (`Home ↔ Musica ↔ Meteo ↔ Shortcuts ↔ Audio ↔ Gaming ↔ Ambient`), **Seek** sulla barra Musica, **Top 5 processi** nel dettaglio CPU/GPU, modalità notte/tema **Automatico**, `USER1` (`Master`/`Mic.`) e `USER2` (StandBy → buio), più **Installa firmware sulla board** dalla pagina `Board`.
3. **Misura budget risorse via SSH (mandami il log completo in caso di anomalie)**:
   ```sh
   ssh root@<IP_BOARD> 'uname -a; free -m; cat /sys/class/thermal/thermal_zone0/temp; top -b -n 2 -d 3 -p $(pidof desk_panel); journalctl -u desk-panel.service -n 50 --no-pager'
   ```
   Su **Buildroot** non c'è `journalctl` né `top -p`: `ssh root@<IP_BOARD> 'uname -a; free -m; cat /sys/class/thermal/thermal_zone0/temp; top -b -n 2 -d 3 | head -15; grep desk_panel /var/log/messages | tail -50'`
   - Criteri sezione 10: `desk_panel` sotto il **30%** medio di un core CPU a 2 agg./s e sotto i **50 MB** di RAM; riconnessione automatica dopo disconnessione/riconnessione del PC.

### Lotto F — Buildroot (immagine minima per release v1.2.0)

- Base: Bootlin `buildroot` + `buildroot-external-st` sul ramo LTS `st/2025.02.12`.
- Configurazione: albero `BR2_EXTERNAL` dedicato in `buildroot/` (`desk_panel_stm32mp157f_dk2_defconfig`, `uboot.fragment`, `linux.fragment`, `rootfs-overlay/`, `post-build.sh`) + script di build `scripts/build-buildroot.ps1`.
- Stack software: TF-A `v2.10-stm32mp-r3`, OP-TEE `4.0.0-stm32mp-r3`, U-Boot `v2023.10-stm32mp-r3` (`CONFIG_BOOTDELAY=0`, `CONFIG_VIDEO` / `CONFIG_FDT_SIMPLEFB` / `SPLASH_SCREEN` disattivati), Linux `v6.6-stm32mp-r3` (`# CONFIG_LOGO is not set`, DRM/KMS + DSI + `OTM8009A` + touch `FT5X06`/`Goodix` + `gpio-keys` + `brcmfmac` + sensore termico STM32), BusyBox + `eudev`, `wpa_supplicant` + firmware Murata `CYW43430`/`1DX`, Dropbear (`-B`, SSH/SFTP senza password in LAN), console seriale `ttySTM0` `115200`.
- Avvio Desk Panel: `/etc/init.d/S20desk-panel` parte subito dopo `eudev` con supervisione automatica (respawn per *Riavvia pannello* e OTA) e rete non bloccante (`/etc/init.d/S41wifi`).
- Compatibilità dual-OS su `settings.c` (`Buildroot <kver>` vs `OpenSTLinux <kver>`), `setup_wifi.sh` e `deploy-board.ps1`.

**Stato Lotto F (4 dicembre): build completata e verificata in WSL.**
- [verificato in WSL] `.\scripts\build-buildroot.ps1` completato con exit `0`: rootfs target **`60 MB`** non compressi (`sdcard.img` `203 MB`, archivio `buildroot/dist/DeskPanel-MP157-Buildroot-v1.2.0.zip` **`29.363.124` byte (~28 MB)**).
- [verificato in WSL] verificati in `output-dk2/images` e `output-dk2/target`: `ALL_FLASH_FILES_OK=1` (`flash.tsv` + `tf-a-stm32mp157_usb.stm32` + `fip-stm32mp157_usb.bin` + `sdcard.img`), `BINARY_MATCH=1` per `/home/root/desk_panel/desk_panel`, `# CONFIG_LOGO is not set`, `extlinux.conf` con `quiet logo.nologo vt.global_cursor_default=0`, firmware `brcmfmac43430-sdio.*` (incl. `st,stm32mp157f-dk2.txt`) e `sftp-server`.
- [verificato sul PC] ricompilati senza warning simulatore Win32, binario ARM statico e `installer/DeskPanel_Setup.exe` (`7.746.186` byte) con rilevamento OS duale (`Buildroot` / `OpenSTLinux`).

**Correzioni del 4 dicembre (prima prova sulla board).** Con la prima immagine `wlan0` non esisteva: `brcmfmac`, `cfg80211` e `mac80211` erano compilati dentro il kernel (`=y` in `linux.fragment`), quindi cercavano il firmware a 0,87 s, prima del mount della rootfs (`Direct firmware load ... failed with error -2`, anche per `regulatory.db`). Il firmware era presente nell'immagine: era sbagliato il momento.
- `linux.fragment`: `CONFIG_CFG80211=m`, `CONFIG_MAC80211=m`, `CONFIG_BRCMFMAC=m` (udev li carica dopo il mount); `S41wifi` fa anche `modprobe brcmfmac`.
- `scripts/build-buildroot.ps1`: se `linux.fragment` cambia (impronta sha256 in `output-dk2/.dp_linux_fragment.sha256`) esegue da solo `linux-dirclean`, perché Buildroot non ricompila il kernel quando cambia il fragment. SSID e password passano a WSL in base64 (caratteri come `$`, `"` o la backtick nella password non rompono più lo script).
- `post-build.sh`: `wpa_passphrase` non esiste in WSL; la chiave PSK (PBKDF2-SHA1, 4096 iterazioni) si calcola con `/usr/bin/python3`, con un'implementazione di riserva perché il `python3` di Buildroot (primo nel `PATH`) non ha `hashlib.pbkdf2_hmac`. Nell'immagine finisce solo la chiave, non la password.
- [verificato in test] chiave identica al vettore IEEE 802.11i (`password`/`IEEE`) con e senza `pbkdf2_hmac`; password con caratteri speciali; password corta rifiutata.
- [verificato sulla board, 4 dicembre] `lsmod`: `brcmfmac`, `brcmutil`, `cfg80211`; dmesg: `Firmware: BCM43430/1 ... version 7.45.98.125`; `wlan0` con `192.168.1.135`. L'avviso `no txcap_blob available (err=-2)` è innocuo (file facoltativo).

**Touch e pulsanti su Buildroot (4 dicembre, dopo la release `v1.2.0`; versione portata a `1.2.1` in `settings.h`, `Cargo.toml`/`Cargo.lock`, installer, README; il nome dello zip Buildroot ora segue `DP_FW_VERSION`).** Sulla board c'era un solo dispositivo di input, `pmic_onkey` (tasto WAKE UP).
- **Pulsanti USER1/USER2:** il device tree del kernel ST (`st/stm32mp157f-dk2.dts`) non ha il nodo `gpio-keys` (OpenSTLinux sì, con USER1 su PA14). Nuovo device tree `buildroot/board/stm32mp157f-dk2/dts/st/stm32mp157f-dk2-deskpanel.dts`: include quello ST e aggiunge USER1 = PA14 → `BTN_0` (muto) e USER2 = PA13 → `BTN_1` (StandBy/buio). Defconfig con `BR2_LINUX_KERNEL_CUSTOM_DTS_DIR` (il file deve stare in `st/`: nella cartella principale dei device tree il kernel 6.6 dà "No rule to make target", errore della prima build; il `.dtb` ST resta in `/boot` come riserva), `post-build.sh` riscrive `extlinux.conf` e si ferma se il `.dtb` manca; lo script di build ricompila il kernel anche quando cambia il device tree o il defconfig. [verificato con dtc] i due pulsanti sui pin giusti.
- **Touch FT6236:** il dispositivo `0-0038` esiste, nessun fornitore in attesa, nessun rinvio, ma il driver non lo aggancia mai da solo; `echo 0-0038 > /sys/bus/i2c/drivers/edt_ft5x06/bind` lo fa comparire subito (`EP0110M09`) [verificato sulla board]. Nel device tree nuovo tolte `panel` (dipendenza fw_devlink dal pannello DSI) e `interrupt-controller` (assenti in OpenSTLinux / DK2 rev. C); come riserva `S20desk-panel` aggancia il touch a mano prima di avviare il pannello. [verificato sulla board, 4 dicembre] con l'immagine nuova: `pmic_onkey`, `gpio-keys` (input1 a 0,69 s) ed `EP0110M09` presenti all'avvio, il pannello trova touch (`event2`, 480×800) e pulsanti. USER1 (muto) e USER2 (StandBy / buio) [verificati sulla board, 4 dicembre]. **OTA [verificato sulla board, 4 dicembre]:** con il codice di sicurezza impostato, pagina Board → Installa: board da `1.2.0` a `1.2.1`, chip "Aggiornata". Difetto trovato: la riga restava su "100 % · Verifica SHA-256 e riavvio pannello…" (la conferma `done` si perde col riavvio del pannello); corretto in `daemon.rs`: se la board ricollegata riporta la versione dell'app, lo stato passa a "installato" [verificato sul PC e sulla board, 4 dicembre].

**Release su GitHub (4 dicembre).** `v1.2.0` e `v1.2.1` pubblicate dalla CI; lo zip Buildroot (senza Wi-Fi, controllato) aggiunto a mano con `gh release upload`. **Difetto della CI trovato sulla `v1.2.1`:** l'installer Windows e il simulatore non erano nella release, perché l'artifact conserva le cartelle (`installer/`, `firmware/build/`) e la release li cercava nella radice, saltandoli senza errore. Corretto `.github/workflows/build.yml` (`**/DeskPanel_Setup.exe`, `**/desk_panel.exe`, `fail_on_unmatched_files: true`); per le release già pubblicate l'installer si aggiunge dall'artifact della run con `gh run download` + `gh release upload`.

#### Flash immagine Buildroot su STM32MP157F-DK2 (senza toccare la SD originale ST)
1. Imposta `SW1` su **`OFF / OFF`**, collega alimentazione su **`CN6`** e cavo dati su **`CN7`** (scheda SD personale **SanDisk 32 GB** inserita).
2. In **STM32CubeProgrammer** (USB → **Refresh** → **Connect**, verificare `DFU in HS Mode`):
   - **Open file**: `buildroot\dist\flashlayout\flash.tsv`
   - **Binaries path**: `...\buildroot\dist\flashlayout`
   - Premi **Download**.
3. Rimetti `SW1` su **`ON / ON`** e riavvia la board.
4. Solo al primo avvio (da seriale `CN11` a `115200`), imposta il Wi-Fi:
   ```sh
   /home/root/desk_panel/setup_wifi.sh "Powerline 1" "PASSWORD_WIFI"
   ```
   *(In alternativa puoi rigenerare in locale un'immagine già con il Wi-Fi salvato eseguendo `.\scripts\build-buildroot.ps1 -WifiSsid "Powerline 1" -WifiPsk "PASSWORD_WIFI"`, credenziali mai salvate nella repo.)*

---

### Lotti G–K (`v1.3.0`, completati su PC/WSL — pronti per code review e prove hardware)

Specifica completa, stati per singolo lotto, istantanee `git write-tree` e **checklist unica delle prove su hardware reale** in **`docs/piano-lotti-G-K.md`**:
- **G** prima configurazione sicura: rete USB `usb0` su CN7, procedura guidata 5 passi nell'app (Wi-Fi, codice di sicurezza, SSH), SSH spento di default nell'immagine pubblica (`S50dropbear` + `set_ssh` senza shell);
- **H** CPU della board: script `scripts/perf-bench.sh` / `Measure-BoardCpu.ps1` + driver DRM con supporto `drmModeDirtyFB(..., &clip, 1)` limitato all'area ruotata effettiva + riduzione invalidazioni LVGL inutili (in attesa della misura reale sulla board);
- **I** aggiornamento automatico dell'app da GitHub (con consenso utente e verifica SHA-256 obbligatoria sul `digest` asset, più OTA opzionale board), app bilingue IT/EN (`i18n.rs`), installer IT/EN e `README.md`/`README.it.md`;
- **J** riepilogo partita (`gaming_summary` per sessioni `>= 60 s`) e notifiche Windows in sola lettura (dopo prova tecnica J2 su Build `26300.10075`: scelta opzione B su `wpndatabase.db` via `winsqlite3.dll`, zero privilegi admin, marcata *sperimentale* e **spenta di default**);
- **K** due PC insieme con arbitrato puro (`pc_select`), standby leggero a `2 s`, cambio manuale da Home (`2 PC`), scelta *PC principale* in *Board* e rifiuto del terzo collegamento (`max_agents`).

### Lotto L (`v1.3.1`, 7 dicembre — completato su PC/WSL, pronto per code review e prove hardware)

Specifica completa, stati per singola parte (L1–L3), istantanee `git write-tree` e checklist delle prove in **`docs/piano-v1.3.1.md`**:
- **L1:** lettura di `CPU temperature` e `CPU power` in sola lettura dalla memoria condivisa `MAHMSharedMemory` di MSI Afterburner (`afterburner.rs`), rimozione completa del supporto PawnIO e pulizia automatica nell'installer dell'eventuale attività/cartella precedente;
- **L2:** campo facoltativo `cpu.power_w` su protocollo e board (Home e Dettaglio CPU), rimozione della riga PawnIO dalle impostazioni board;
- **L3:** codifica URI di `wpndatabase.db` in `notifications.rs`, aggiornamento documentazione e versione `1.3.1`.

Esclusi: firma a pagamento dell'installer, configurazione via Bluetooth (sostituita dalla rete USB su CN7).

## 9. To Do / To Test (idee non ancora approvate per l'implementazione)

- **Verifica hardware `v1.3.1` su board reale e PC Windows:** esecuzione completa della checklist finale in `docs/piano-v1.3.1.md` (lettura temperatura e consumo CPU da MSI Afterburner, aggiornamento silenzioso in-app `1.3.0` → `1.3.1` con eventuale pulizia di `DeskPanel CPU Temp`, notifiche) e prove multi-PC rimaste dalla `v1.3.0`.
- **Conferma del primo codice sullo schermo della board** (*"Accettare il codice da PC-X?"*), al posto della fiducia al primo uso via rete.
- **Codice di sicurezza non in chiaro** sulla LAN (challenge-response HMAC).
- **HWiNFO** come seconda sorgente per temperatura e consumo CPU, per chi non usa MSI Afterburner.
- **Cambio dispositivo di uscita audio (cuffie / casse)**: Windows non ha un'API ufficiale documentata, servirebbe un'interfaccia COM non documentata.
- **Collegamento solo USB permanente (CN7)** come alternativa al Wi-Fi (oggi `usb0` funziona già per la configurazione iniziale e come ripiego).
- **Cortex-M4**: LED di stato, pulsanti, ventola PWM.
- **Supporto/case** per la board sulla scrivania.
- **Coming soon** (idee approvate, non pianificate): riquadri **Home Assistant** (mancano i dispositivi per provarli), **shortcut in base all'app in primo piano**, **Timer / Pomodoro** sull'orologio ambient.

---

## 10. Verifiche a ogni lotto

- **Firmware**: compila senza warning (x86 e ARM, `-Wall -Wextra`); test di parser e rete se toccati; deploy sulla board; `top` (CPU di `desk_panel`), `free -m`, temperatura SoC (`cat /sys/class/thermal/thermal_zone0/temp`).
- **Agent**: `cargo build --release` sul PC senza warning; prova reale con la board; per discovery e protocollo, test anche senza board (simulatore `run-simulator.ps1`).
- **Board, prova completa**: accensione con solo CN6 → Desk Panel in pochi secondi → collegamento automatico al PC → tutte le schermate → swipe → pulsanti USER1/USER2 → staccare e riattaccare il PC (rete) → la board si ricollega da sola.
- **Budget board**: app sotto i 50 MB di RAM e sotto il 30% medio di un core a 2 aggiornamenti al secondo.
- Foto dello schermo reale per le parti visive.

---

## 11. Riferimenti

- PhoneBox (ispirazione): https://github.com/ersinkoc/phonebox
- ST, STM32MP157F-DK2: https://www.st.com/en/evaluation-tools/stm32mp157f-dk2.html
- Wiki ST, hardware DKx: https://wiki.st.com/stm32mpu/wiki/STM32MP157x-DKx_-_hardware_description
- Wiki ST, primo avvio: https://wiki.st.com/stm32mpu/wiki/STM32MP15_Discovery_kits_-_starting_for_the_first_time
- Wiki ST, Wi-Fi: https://wiki.st.com/stm32mpu/wiki/How_to_setup_a_WLAN_connection
- Wiki ST, tempo di boot: https://wiki.st.com/stm32mpu/index.php/How_to_optimize_the_boot_time
- Bootlin, Buildroot per STM32MP1: https://bootlin.com/blog/tag/stm32mp1/
- LVGL 9.2: https://docs.lvgl.io/9.2/
- Google Sans Flex (OFL): https://fonts.google.com/specimen/Google+Sans+Flex
- Open-Meteo: https://open-meteo.com/
