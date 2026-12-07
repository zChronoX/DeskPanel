<div align="center">
  <img src="assets/logo-banner.svg" alt="Desk Panel MP157 — Liquid Glass Dashboard" width="100%" />

  <br />

  [English](README.md) · **Italiano**

  <br /><br />

  [![CI Build](https://img.shields.io/github/actions/workflow/status/zChronoX/DeskPanel/build.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=Build)](https://github.com/zChronoX/DeskPanel/actions)
  [![Versione](https://img.shields.io/badge/Versione-v1.3.1-0A6CF0?style=flat-square)](docs/piano-v1.3.1.md)
  [![Hardware](https://img.shields.io/badge/Target-STM32MP157F--DK2-0A6CF0?style=flat-square&logo=stmicroelectronics&logoColor=white)](https://www.st.com/en/evaluation-tools/stm32mp157f-dk2.html)
  [![Firmware](https://img.shields.io/badge/Firmware-C11%20%C2%B7%20LVGL%20v9.2-1E293B?style=flat-square&logo=c&logoColor=white)](firmware/)
  [![PC Agent](https://img.shields.io/badge/Windows%20Agent-Rust%20Native-D97714?style=flat-square&logo=rust&logoColor=white)](pc-agent/)
  [![Display](https://img.shields.io/badge/Display-800%C3%97480%20MIPI--DSI-129458?style=flat-square)](docs/progetto-dashboard-mp157.md)
  [![License](https://img.shields.io/badge/License-MIT-634EE8?style=flat-square)](LICENSE)

  <p align="center">
    <strong>Dashboard hardware da scrivania in stile <em>Liquid Glass</em> per monitoraggio PC, mixer audio per-app, controllo multimediale e shortcuts touch su STM32MP157F-DK2.</strong>
  </p>
</div>

---

## Panoramica

**Desk Panel MP157** trasforma la scheda **STM32MP157F-DK2** (dual Cortex-A7 + display capacitivo MIPI-DSI da 4" `800×480`) in un pannello da scrivania indipendente, reattivo e curato nei dettagli tipografici, abbinato a un **servizio nativo Windows 11 scritto in Rust**.

L'interfaccia adotta un linguaggio visivo **Liquid Glass** progettato specificamente per restare leggerissimo sull'hardware embedded: fondali atmosferici pre-renderizzati (zero *gaussian blur* per frame), *dirty clipping* DRM ruotato su sole aree cambiate, font **Google Sans Flex** (`ExtraLight 200`, `Light 300`, `Regular 400` con cifre tabulari `tnum`), icone vettoriali supersampled `A8` e 6 palette cromatiche in variante **Chiara**, **Scura** e **Automatica** (sincronizzata con la modalità notte).

---

## Galleria Interfaccia

### Dashboard Embedded (`800×480` · C11 + LVGL v9.2)

| Home — Tema Chiaro (*Ghiaccio*) | Musica — Cover reale & Tinta adattiva |
| :---: | :---: |
| ![Home Light](assets/preview-home-light.png) | ![Music Dark](assets/preview-music-dark.png) |
| **Dettaglio 60s CPU — Top 5 processi & Thread** | **Dettaglio 60s GPU — Top 5 VRAM & *Borgogna*** |
| ![CPU Detail](assets/preview-cpu-detail.png) | ![GPU Detail](assets/preview-gpu-detail.png) |
| **Schermata Gaming — FPS & Frametime (RTSS)** | **Impostazioni Board — Touch & Notte** |
| ![Gaming Dark](assets/preview-gaming-dark.png) | ![Board Settings](assets/preview-settings-board.png) |

### Applicazione Desktop Windows (`Rust` + `egui` · Bilingue IT/EN · 8 Pagine)

<div align="center">
  <img src="assets/preview-desktop-app.png" alt="Desk Panel Desktop Settings App" width="92%" />
</div>

---

## Caratteristiche Principali

- **7 Schermate Swipe (Dock da 7 icone) + Vista Dettaglio 60s + Impostazioni**:
  - **Home**: ora/data, stato connessione, meteo sintetico, mini-player con copertina, gauge ad arco `270°` per CPU e GPU, barre RAM/VRAM, traffico di rete con **Ping RTT (`ms`)** in tempo reale e utilizzo disco sommato sui dischi fisici.
  - **Dettaglio 60 secondi (Tap su CPU o GPU)**: grafico storico a doppia serie (carico `%` e temperatura `°C`), statistiche *Min / Media / Picco*, **barre individuali dei thread CPU** / telemetria GPU (Potenza `W`, VRAM, Clock `MHz`, Ventola `%`) e **Top 5 processi CPU o VRAM NVIDIA** raccolti su domanda solo mentre la vista è aperta.
  - **Musica + Copertina, Seek & Tinta Adattiva**: integrazione diretta con WinRT GSMTC (*Spotify*, *YouTube* e *YouTube Music*), controllo persistente anti-farfallio della copertina per 6 s al cambio brano, upscaling morbido per miniature piccole, barra interattiva **Seek** (`TryChangePlaybackPositionAsync`) e slider volume dell'app attiva.
  - **Audio Deck CoreAudio**: mixer multi-canale verticale adattivo (mostra **Master** e applicazioni effettivamente attive) con fader a pillola e **pulsante muto con icona altoparlante**.
  - **Meteo Open-Meteo per Coordinate**: ricerca città univoca con latitudine/longitudine, condizioni attuali, 4 tessere uniformi (*Umidità*, *Vento + direzione*, *Pioggia %*, *Alba · Tramonto*), **prossime ore** e previsioni a **5 giorni con probabilità di pioggia**.
  - **Shortcuts Touch (8 Azioni)**: griglia `4×2` personalizzabile dall'app PC con **16 icone A8**, etichette categoria discrete, apertura siti/app e azioni di sistema (*Muto Master*, *Muto Microfono*, *Play/Pausa*, *Screenshot*, *Blocca PC*, *Gestione attività*).
  - **Gaming (RTSS Solo Lettura) + Riepilogo Partita**: FPS istantanei, media configurabile (`5 s` / `30 s` / `Sessione`), `1% low`, **grafico frametime 60 s**, nome gioco e durata sessione da `RTSSSharedMemoryV2` (con fallback CPU/GPU senza RTSS), apertura/chiusura automatica all'avvio del gioco, luminosità piena opzionale e **card flottante di riepilogo 10 s** a fine sessione (`>= 60 s`).
  - **Due PC Insieme (Fisso + Portatile)**: supporto fino a **2 agent Windows contemporanei** sulla stessa board con arbitrato automatico (scelta manuale al tocco in Home `2 PC` > gioco attivo > ultimo utilizzo `idle_s` con isteresi 10 s > PC principale) e standby leggero a `2 s` sul PC secondario.
  - **Notifiche Windows in Sola Lettura *(Sperimentali, spente di default)***: banner discreto in alto (6 s, coda max 3, swipe in alto per chiudere) via lettura read-only di `wpndatabase.db` (zero privilegi admin), elenco app consentite, opzione *Solo nome app*, silenzio Notte/Gaming e pulsante unico *Muto mic* per chiamate.
  - **Modalità Notte, Orologio Ambient & Tasti Fisici DK2**: fascia oraria programmata (`23:00 -> 07:00`), tema **Automatico** (`Chiaro`/`Scuro` al cambio giorno/notte), attenuazione backlight MIPI-DSI, **`USER1`** configurabile (*Muto Master* o *Muto Microfono* con OSD) e **`USER2`** (*StandBy → Buio `0%`*).
- **Servizio Windows Nativo in Rust (`desk_panel_agent.exe`)**:
  - Architettura a doppio livello: in background gira come puro processo Win32 nella **System Tray** (`0%` GPU); cliccando sull'icona (o *App PC* sulla board) si apre l'interfaccia desktop a **8 pagine** (`Panoramica`, `Board`, `Aspetto`, `Schermo`, `Meteo`, `Azioni`, `Gaming`, `Sistema`) in stile *Liquid Glass* + *Material 3* con **Google Sans Flex**.
  - **Interfaccia bilingue (`Italiano` / `English` / `Automatica`)**: rileva la lingua di Windows o si cambia al volo da *Sistema → Lingua dell'app*; formati decimali localizzati (virgola in IT, punto in EN).
  - **Controllo aggiornamenti GitHub con verifica SHA-256**: verifica automatica delle release stabili (all'avvio e ogni 24 h) o manuale da *Sistema*, verifica il `digest` SHA-256 dell'asset prima dell'avvio dell'installer e supporta l'OTA automatico opzionale della board (saltato durante il Gaming).
  - **Procedura guidata via USB in 5 passi (`CN7`)**: scansione e collegamento Wi-Fi 2,4 GHz dal PC senza digitare password sulla seriale, generazione CSPRNG del **codice di sicurezza LAN**, attivazione/disattivazione sicura di **SSH (Dropbear, spento di default)** e invio **OTA verificato SHA-256**.
  - **Sicurezza LAN & Zero Shell sulla Board**: le operazioni sensibili (`set_wifi`, `set_ssh`, `fw_ota`) richiedono il token su Wi-Fi/LAN oppure la connessione USB diretta; nessun segreto è presente nelle immagini pubbliche Buildroot.
  - **Sincronizzazione Automatica con Monitor PC & `Win+L`**: allinea lo schermo della board al blocco di Windows o alla sospensione del monitor.
  - **Temperatura e Consumo CPU in Sola Lettura (MSI Afterburner)**: legge `CPU temperature` e `CPU power` dalla memoria condivisa `MAHMSharedMemory` di MSI Afterburner (sola lettura, nessun driver proprietario, nessuna richiesta UAC, sicuro con gli anti-cheat). Richiede MSI Afterburner aperto con entrambi i sensori attivi nella scheda *Monitoraggio*.

---

## Architettura di Sistema

```mermaid
flowchart LR
    subgraph PC["Windows 11 PC (Ethernet / LAN)"]
        NVML["NVIDIA NVML\n(nvml.dll)"] --> AGENT
        GSMTC["WinRT GSMTC\n(Spotify / YouTube + Cover)"] --> AGENT
        CA["CoreAudio COM\n(Mixer per-app)"] --> AGENT
        AB["MSI Afterburner\n(MAHMSharedMemory, Sola lettura)"] -.-> AGENT
        AGENT["Rust Background Agent\n(System Tray + IPC + Updater)"] <--> UI["Liquid Glass UI\n(8 Pagine IT/EN)"]
    end

    subgraph BOARD["STM32MP157F-DK2 (Wi-Fi 2.4 GHz / USB CN7)"]
        NET["Server TCP + UDP Discovery\n(Porta 7777 · Auth Token)"] <--> LVGL["Firmware C11 + LVGL v9.2\n(800×480 DRM/KMS + Touch + GPIO)"]
    end

    AGENT <== "TCP :7777 (JSON Stream + OTA + Setup)\nUDP :7777 (Auto-Discovery)" ==> NET
```

---

## Struttura della Repository

```text
├── assets/                     # Banner SVG e screenshot dell'interfaccia
├── buildroot/                  # Albero Buildroot minimale STM32MP157F-DK2 (zero logo ST, avvio rapido)
│   ├── board/stm32mp157f-dk2/  # Frammenti U-Boot/Linux, overlay init.d/Wi-Fi e post-build.sh
│   └── configs/                # Defconfig desk_panel_stm32mp157f_dk2_defconfig (Linux 6.6 + Bootlin)
├── docs/
│   └── progetto-dashboard-mp157.md  # Documento completo di design, hardware e note tecniche
├── firmware/                   # Applicazione C11 + LVGL v9.2 (STM32MP157F-DK2 + Simulatore Win32)
│   ├── cmake/                  # Toolchain file per cross-compilazione ARM Cortex-A7 (NEON hard-float)
│   ├── dist/                   # Binario ARM statico precompilato (desk_panel) pronto al deploy
│   ├── lib/lvgl/               # Submodule LVGL v9.2.2
│   ├── scripts/                # Script Linux per stop Weston, setup Wi-Fi e servizio systemd
│   ├── src/                    # Sorgenti C (UI Liquid Glass, parser JSON, OTA SHA-256, DRM/KMS + touch)
│   ├── tests/                  # Unit test C lato host (`test_drm_clip`)
│   └── tools/                  # Generatore font Google Sans Flex (tnum) e icone supersampled A8
├── installer/
│   └── desk_panel.iss          # Script Inno Setup 6 multilingua (IT/EN) per DeskPanel_Setup.exe
├── pc-agent/                   # Servizio nativo Windows & Pannello Desktop Liquid Glass in Rust
│   ├── assets/                 # Icona .ico multi-risoluzione e font Google Sans Flex TTF
│   └── src/                    # Moduli Rust (daemon, afterburner, i18n, updater, gaming/RTSS, fw_ota, nvml, media, audio, weather, ui/)
└── scripts/                    # Script PowerShell di build, misura CPU, simulazione e deploy
```

---

## Hardware e Collegamenti (`STM32MP157F-DK2`)

| Connettore / Switch | Funzione | Utilizzo sulla scrivania |
| :--- | :--- | :--- |
| **`CN6` (`PWR_IN` USB-C)** | Alimentazione `5 V / 3 A` (cavo USB-C ↔ USB-C) | **Collegato** (unico cavo necessario in Wi-Fi) |
| **`CN7` (`USB_OTG` USB-C)** | Flash microSD via DFU e prima configurazione guidata USB CDC-NCM (`192.168.7.1`) | **Collegato al primo setup** tramite wizard nell'app; poi opzionale |
| **`CN11` (`ST-LINK` micro-USB)** | Console seriale Linux (`115200 8N1`) | Scollegato (debug avanzato; sull'immagine pubblica Buildroot `root` non ha una password utilizzabile finché non la imposti con la procedura guidata al passo SSH, quindi dalla seriale non si entra per scelta) |
| **`SW1` (`BOOT0` / `BOOT2`)** | `ON / ON` (`1 / 1`) = Boot normale da microSD<br>`OFF / OFF` (`0 / 0`) = Forced USB Boot (flash DFU) | Impostato su **`ON / ON`** |

---

## Installazione e Avvio Rapido

### 1. Lato PC Windows (Installer o Simulatore)

1. Esegui l'installer bilingue **`DeskPanel_Setup.exe`** (generabile con `.\scripts\build-all.ps1` o scaricabile dalla sezione *Releases*):
   - Installa `desk_panel_agent.exe` senza richiedere privilegi di amministratore;
   - Configura l'avvio silenzioso automatico al login di Windows e riavvia automaticamente l'agent dopo gli aggiornamenti in-app;
   - Aggiunge il collegamento **Desk Panel MP157** nel Menu Start.
2. Per testare subito l'intera dashboard sul PC anche **senza scheda fisica**, avvia il simulatore `800×480` collegato in tempo reale all'agent Rust:
   ```powershell
   .\scripts\run-simulator.ps1 -OpenSettings
   ```

### 2. Lato Scheda STM32MP157F-DK2 (Primo Avvio & Wizard USB)

Puoi scegliere tra due sistemi operativi compatibili sulla microSD personale (la microSD originale ST non va mai toccata):

#### Opzione A — Immagine Buildroot minimale *(Consigliata: avvio rapido, zero loghi ST, SSH spento di default)*
1. Imposta gli switch `SW1` sul retro su `OFF / OFF`, collega `CN6` (alimentazione) e `CN7` (dati al PC) e flasha `buildroot\dist\flashlayout\flash.tsv` *(Binaries path = `...\buildroot\dist\flashlayout`)* con **STM32CubeProgrammer** (o genera da zero in WSL con `.\scripts\build-buildroot.ps1`).
2. Riporta `SW1` su `ON / ON` e riavvia mantenendo collegato il cavo `CN7` al PC: Windows rileva la rete USB CDC-NCM della board (`192.168.7.1`) e l'app apre la **procedura guidata in 5 passi** per configurare Wi-Fi, codice di sicurezza LAN e stato di SSH senza dover usare la console seriale. Nota: sull'immagine pubblica `root` non ha una password utilizzabile finché non viene impostata nel passo SSH (login seriale disabilitato per sicurezza), e spegnere SSH dalla pagina *Sistema* ferma Dropbear lasciando impostata la password di `root`.

#### Opzione B — OpenSTLinux Starter Package ST
1. **Scrittura OpenSTLinux sulla microSD** (procedura dettagliata in [`docs/progetto-dashboard-mp157.md`](docs/progetto-dashboard-mp157.md)), poi riporta `SW1` su `ON / ON`.
2. **Deploy del Firmware e Avvio Automatico**:
   ```powershell
   .\scripts\deploy-board.ps1 <IP_BOARD> -InstallService -HideStSplash -StartNow
   ```
3. **Configurazione Wi-Fi 2.4 GHz**: usa la procedura guidata nell'app oppure `/home/root/desk_panel/setup_wifi.sh "NOME_WIFI_2.4GHZ" "PASSWORD_WIFI"`. Lasciando poi solo l'alimentazione su `CN6`, l'agent sul PC rileva la board in rete via **UDP Auto-Discovery (`:7777`)**.

---

## Compilazione da Sorgenti

### Prerequisiti su Windows 11
- **MinGW-w64 (GCC + WinRes)**, **CMake** e **Ninja**
- **Rust (`stable-x86_64-pc-windows-gnu`)**
- **Inno Setup 6** *(per creare `DeskPanel_Setup.exe`)*
- *(Opzionale per ricompilare il binario ARM Linux o l'immagine Buildroot)*: **WSL2 (`Ubuntu 24.04`)** con `gcc-arm-linux-gnueabihf`, `cmake` e `ninja-build`

### Clone e Build Completa

```powershell
git clone --recurse-submodules https://github.com/zChronoX/DeskPanel.git
cd DeskPanel

# Compila Simulatore Win32, Agent Rust e Installer DeskPanel_Setup.exe
# (aggiungi -BuildArm per ricompilare anche firmware/dist/desk_panel via WSL)
.\scripts\build-all.ps1 -BuildArm
```

---

## Controlli Rapidi e Scorciatoie

| Input sulla Board / Simulatore | Azione |
| :--- | :--- |
| **Swipe Orizzontale Sinistra / Destra** | Scorre tra le 7 schermate principali (`Home ↔ Musica ↔ Meteo ↔ Shortcuts ↔ Audio ↔ Gaming ↔ Orologio Ambient`) o torna alla Home da *Dettaglio* / *Impostazioni* |
| **Tap su card CPU / GPU** *(tasti `C` / `G`)* | Apre la vista **Dettaglio ultimi 60 secondi** con **Top 5 processi CPU / VRAM** |
| **Tasto `F`** *(solo Simulatore)* | Apre la schermata **Gaming** |
| **Tap su `⚙`** *(tasto `S`)* | Apre/chiude le **Impostazioni** sulla board |
| **Pulsante fisico `USER1`** *(tasto `M`)* | Attiva/disattiva il **Muto Audio Master** oppure **Muto Microfono** (configurabile) con notifica OSD |
| **Pulsante fisico `USER2`** *(tasto `B`)* | 1° tocco: **Orologio StandBy attenuato** · 2° tocco: **Buio totale (`0%`)** |
| **Tasto `T` / `D`** *(solo Simulatore)* | Alterna tema Chiaro/Scuro (`T`) o modalità Demo (`D`) |

---

## Licenza

Distribuito sotto licenza **[MIT](LICENSE)**.
