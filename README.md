<div align="center">
  <img src="assets/logo-banner.svg" alt="Desk Panel MP157 — Liquid Glass Dashboard" width="100%" />

  <br />

  [![CI Build](https://img.shields.io/github/actions/workflow/status/zChronoX/DeskPanel/build.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=Build)](https://github.com/zChronoX/DeskPanel/actions)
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

L'interfaccia adotta un linguaggio visivo **Liquid Glass** progettato specificamente per restare leggerissimo sull'hardware embedded: fondali atmosferici pre-renderizzati (zero *gaussian blur* per frame), font **Inter** con cifre tabulari (`tnum`), icone supersampled `A8` e 6 palette cromatiche in variante **Chiara** e **Scura**.

---

## Galleria Interfaccia

### Dashboard Embedded (`800×480` · C11 + LVGL v9.2)

| Home — Tema Chiaro (*Ghiaccio*) | Musica — Cover reale & Tinta adattiva |
| :---: | :---: |
| ![Home Light](assets/preview-home-light.png) | ![Music Dark](assets/preview-music-dark.png) |
| **Dettaglio 60s CPU — 12 Thread in tempo reale** | **Dettaglio 60s GPU — Tema *Borgogna* & OSD** |
| ![CPU Detail](assets/preview-cpu-detail.png) | ![GPU Detail](assets/preview-gpu-detail.png) |

### Applicazione Desktop Windows (`Rust` · *Liquid Glass* Control Panel)

<div align="center">
  <img src="assets/preview-desktop-app.png" alt="Desk Panel Desktop Settings App" width="92%" />
</div>

---

## Caratteristiche Principali

- **7 Schermate Touch + Vista Dettaglio 60s**:
  - **Home**: ora/data, stato connessione, meteo sintetico, mini-player con copertina, gauge ad arco `270°` per CPU e GPU, barre RAM/VRAM, traffico di rete con **Ping RTT (`ms`)** in tempo reale e utilizzo disco.
  - **Dettaglio 60 secondi (Tap su CPU o GPU)**: grafico storico a doppia serie (carico `%` e temperatura `°C`), statistiche *Min / Media / Picco*, **barre individuali dei thread CPU** e telemetria dedicata GPU (Potenza `W`, VRAM `MB`, Clock `MHz`, Ventola `%`).
  - **Musica + Copertina & Tinta Adattiva**: integrazione diretta con la sessione multimediale di Windows 11 (*Spotify*, *YouTube* e *YouTube Music* su browser), ritaglio automatico `1:1` senza bande nere, invio JPEG *una tantum* al cambio brano, alone colorato adattivo e slider volume dell'app musicale attiva.
  - **Audio Deck CoreAudio**: mixer multi-canale verticale per **Master** e singole applicazioni Windows (`Chrome`, `Spotify`, `Discord`, ecc.) con controllo volume e *Mute* bidirezionale.
  - **Meteo Open-Meteo**: condizioni attuali e previsioni a 5 giorni per qualsiasi città del mondo.
  - **Shortcuts Touch (8 Azioni)**: griglia `4×2` personalizzabile da PC per aprire siti web su Chrome, lanciare applicazioni o eseguire azioni di sistema (*Muto Master*, *Screenshot*, *Blocca PC*).
  - **Orologio StandBy, Swipe Touch & Controllo Hardware DK2**: navigazione touch con **swipe orizzontale** tra le schermate, sincronizzazione istantanea dell'ora locale dal PC (senza batteria RTC), attenuazione automatica della retroilluminazione MIPI-DSI e supporto ai pulsanti fisici **`USER1`** (*Muto istantaneo con notifica OSD*) e **`USER2`** (*StandBy → Buio totale `0%` backlight*).
- **Servizio Windows Nativo in Rust (`desk_panel_agent.exe`)**:
  - Architettura a doppio livello: in background gira come puro processo Win32 nella **System Tray** (`0%` GPU, menu contestuale rapido per *StandBy/Buio*, *Tema* e *PawnIO*); cliccando sull'icona nella Tray (o sul pulsante *App PC* sulla board) si apre il pannello nativo *Liquid Glass* che rilascia l'intera memoria grafica appena chiuso.
  - **Sincronizzazione Automatica con Monitor PC & `Win+L`**: attenua in *Orologio StandBy* (o spegne a `0%`) il display della board non appena blocchi la sessione di Windows o il monitor del PC entra in sospensione, risvegliandolo all'istante al tuo ritorno.
  - **Compatibilità Anti-Cheat (FACEIT / Vanguard)**: la lettura della temperatura CPU tramite *LibreHardwareMonitor + PawnIO* è **strettamente opzionale e spenta di default** (nessun processo helper né handle al driver aperto finché non viene attivata dall'utente).
- **Wi-Fi a Cavo Singolo, Auto-Discovery UDP (`:7777`) & Token LAN Opzionale**:
  - Sulla scrivania basta **un solo cavo USB-C** (alimentazione `CN6`): l'agent sul PC (anche se collegato in Ethernet / Powerline) individua automaticamente l'IP della board in Wi-Fi tramite broadcast UDP, sincronizza in `< 40 ms` tutte le impostazioni (`PC ↔ Board`) e supporta un **codice di sicurezza LAN opzionale** per reti condivise.

---

## Architettura di Sistema

```mermaid
flowchart LR
    subgraph PC["Windows 11 PC (Ethernet / LAN)"]
        NVML["NVIDIA NVML\n(nvml.dll)"] --> AGENT
        GSMTC["WinRT GSMTC\n(Spotify / YouTube + Cover)"] --> AGENT
        CA["CoreAudio COM\n(Mixer per-app)"] --> AGENT
        PAWN["PawnIO Helper\n(Opzionale ON/OFF)"] -.-> AGENT
        AGENT["Rust Background Agent\n(System Tray + IPC)"] <--> UI["Liquid Glass UI\n(Pannello Impostazioni)"]
    end

    subgraph BOARD["STM32MP157F-DK2 (Wi-Fi 2.4 GHz)"]
        NET["Server TCP + UDP Discovery\n(Porta 7777)"] <--> LVGL["Firmware C11 + LVGL v9.2\n(800×480 DRM/KMS + Touch + GPIO)"]
    end

    AGENT <== "TCP :7777 (JSON Stream + Sync)\nUDP :7777 (Auto-Discovery)" ==> NET
```

---

## Struttura della Repository

```text
├── assets/                     # Banner SVG e screenshot dell'interfaccia
├── docs/
│   └── progetto-dashboard-mp157.md  # Documento completo di design, hardware e note tecniche
├── firmware/                   # Applicazione C11 + LVGL v9.2 (STM32MP157F-DK2 + Simulatore Win32)
│   ├── cmake/                  # Toolchain file per cross-compilazione ARM Cortex-A7 (NEON hard-float)
│   ├── dist/                   # Binario ARM statico precompilato (desk_panel) pronto al deploy
│   ├── lib/lvgl/               # Submodule LVGL v9.2.2
│   ├── scripts/                # Script Linux per stop Weston, setup Wi-Fi e servizio systemd
│   ├── src/                    # Sorgenti C (UI Liquid Glass, parser JSON, decoder JPEG, touch/backlight)
│   └── tools/                  # Generatore font Inter con cifre tabulari (tnum) e icone A8
├── installer/
│   └── desk_panel.iss          # Script Inno Setup 6 per generare DeskPanel_Setup.exe
├── pc-agent/                   # Servizio nativo Windows & Pannello Desktop Liquid Glass in Rust
│   ├── assets/                 # Icona .ico multi-risoluzione e font Inter TTF
│   ├── pawnio-helper/          # Micro-helper opzionale .NET 8 per temperatura CPU (PawnIO)
│   └── src/                    # Moduli Rust (daemon, tray, nvml, media, audio, weather, ui/)
└── scripts/                    # Script PowerShell di build, simulazione rapida e deploy SSH
```

---

## Hardware e Collegamenti (`STM32MP157F-DK2`)

| Connettore / Switch | Funzione | Utilizzo a regime sulla scrivania |
| :--- | :--- | :--- |
| **`CN6` (`PWR_IN` USB-C)** | Alimentazione `5 V / 3 A` (cavo USB-C ↔ USB-C) | **Collegato** (unico cavo necessario in Wi-Fi) |
| **`CN7` (`USB_OTG` USB-C)** | Programmazione microSD via STM32CubeProgrammer (DFU) | Scollegato (usato solo per il primo flash) |
| **`CN11` (`ST-LINK` micro-USB)** | Console seriale Linux (`115200 8N1`) | Scollegato (utile solo al primo setup) |
| **`SW1` (`BOOT0` / `BOOT2`)** | `ON / ON` (`1 / 1`) = Boot normale da microSD<br>`OFF / OFF` (`0 / 0`) = Forced USB Boot (flash DFU) | Impostato su **`ON / ON`** |

---

## Installazione e Avvio Rapido

### 1. Lato PC Windows (Installer o Simulatore)

1. Esegui l'installer **`DeskPanel_Setup.exe`** (generabile con `.\scripts\build-all.ps1` o scaricabile dalla sezione *Releases*):
   - Installa `desk_panel_agent.exe` senza richiedere privilegi di amministratore;
   - Configura l'avvio silenzioso automatico al login di Windows;
   - Aggiunge il collegamento **Desk Panel MP157** nel Menu Start.
2. Per testare subito l'intera dashboard sul PC anche **senza scheda fisica**, avvia il simulatore `800×480` collegato in tempo reale all'agent Rust:
   ```powershell
   .\scripts\run-simulator.ps1 -OpenSettings
   ```

### 2. Lato Scheda STM32MP157F-DK2 (Primo Avvio e Wi-Fi)

1. **Scrittura OpenSTLinux sulla microSD** (es. *SanDisk microSDHC 32 GB UHS-I*):
   - Imposta gli switch `SW1` sul retro su `OFF / OFF`, collega `CN6` (alimentazione) e `CN7` (dati al PC) e scrivi il layout `.tsv` dello *Starter Package* ST tramite **STM32CubeProgrammer** (procedura dettagliata in [`docs/progetto-dashboard-mp157.md`](docs/progetto-dashboard-mp157.md)).
   - Riporta `SW1` su `ON / ON` e riavvia la board.
2. **Deploy del Firmware e Attivazione Servizio Automatico**:
   Dal PC Windows, invia il binario statico ARM (`firmware/dist/desk_panel`) e attiva l'avvio automatico al boot con un solo comando:
   ```powershell
   .\scripts\deploy-board.ps1 <IP_BOARD> -InstallService -StartNow
   ```
3. **Configurazione Wi-Fi 2.4 GHz (Modalità 1 solo cavo)**:
   Dalla console seriale (`CN11`) o via SSH, esegui lo script incluso:
   ```sh
   /home/root/desk_panel/setup_wifi.sh "NOME_WIFI_2.4GHZ" "PASSWORD_WIFI"
   ```
   Da questo momento puoi scollegare Ethernet e cavi dati: lasciando solo l'alimentazione su `CN6`, l'agent Rust sul PC rileverà automaticamente la board sulla rete locale via **UDP Auto-Discovery (`:7777`)**.

---

## Compilazione da Sorgenti

### Prerequisiti su Windows 11
- **MinGW-w64 (GCC + WinRes)**, **CMake** e **Ninja**
- **Rust (`stable-x86_64-pc-windows-gnu`)**
- **.NET 8 SDK** *(per l'helper opzionale PawnIO)* e **Inno Setup 6** *(per creare `DeskPanel_Setup.exe`)*
- *(Opzionale per ricompilare il binario ARM Linux)*: **WSL2 (`Ubuntu 24.04`)** con `gcc-arm-linux-gnueabihf`, `cmake` e `ninja-build`

### Clone e Build Completa

```powershell
git clone --recurse-submodules https://github.com/zChronoX/DeskPanel.git
cd DeskPanel

# Compila Simulatore Win32, Helper PawnIO, Agent Rust e Installer DeskPanel_Setup.exe
# (aggiungi -BuildArm per ricompilare anche firmware/dist/desk_panel via WSL)
.\scripts\build-all.ps1 -BuildArm
```

---

## Controlli Rapidi e Scorciatoie

| Input sulla Board / Simulatore | Azione |
| :--- | :--- |
| **Swipe Orizzontale Sinistra / Destra** | Scorre tra le schermate principali (o torna alla Home da *Dettaglio* / *Impostazioni*) |
| **Tap su card CPU / GPU** *(tasti `C` / `G`)* | Apre la vista **Dettaglio ultimi 60 secondi** |
| **Tap su `⚙`** *(tasto `S`)* | Apre/chiude le **Impostazioni** sulla board |
| **Pulsante fisico `USER1`** *(tasto `M`)* | Attiva/disattiva il **Muto Audio Master** con notifica OSD |
| **Pulsante fisico `USER2`** *(tasto `B`)* | 1° tocco: **Orologio StandBy attenuato** · 2° tocco: **Buio totale (`0%`)** |
| **Tasto `T` / `D`** *(solo Simulatore)* | Alterna tema Chiaro/Scuro (`T`) o modalità Demo (`D`) |

---

## To Do / To Test

Idee approvate da provare, non ancora in sviluppo (piano completo in [`docs/progetto-dashboard-mp157.md`](docs/progetto-dashboard-mp157.md), sezioni 8 e 9):

- [ ] **Riepilogo della partita** *(To Test)*: quando chiudi un gioco, la board mostra per qualche secondo FPS medi, 1% low, temperature massime e durata della sessione.
- [ ] **Luminosità piena in gioco** *(To Test)*: durante la schermata Gaming la board ignora la modalità notte e torna a piena luminosità.

---

## Licenza

Distribuito sotto licenza **[MIT](LICENSE)**.
