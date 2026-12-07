# Desk Panel MP157 — piano della `v1.3.1` (Lotto L)

> Piano approvato il 7 dicembre 2026, dopo la release `v1.3.0`. Base di partenza: tag `v1.3.0`, commit `35c5a73` su `main`.
> Valgono le regole della sezione 0 di `docs/piano-lotti-G-K.md` (git, segreti, qualità, sicurezza, compatibilità, interfaccia, hardware, lingua).
> Ogni parte, finita, va descritta nella sua sezione **"Stato"** di questo file e poi rivista con una code review.
> Ogni affermazione va marcata **[verificato …]** (dove e come) oppure **[da verificare]**.

**Obiettivo della versione.** Temperatura e consumo della CPU funzionanti senza driver nostri: si leggono da **MSI Afterburner** (memoria condivisa `MAHMSharedMemory`) e il programma di supporto PawnIO viene **tolto del tutto**. In più, le piccole correzioni emerse dalla code review e dalle prove della `v1.3.0`.

**Perché (sezione 9.6 di `docs/piano-lotti-G-K.md`).** Sul PC di sviluppo (Ryzen 5 3600, PawnIO 2.2.0 già presente) il programma di supporto PawnIO risponde `null` anche da amministratore. MSI Afterburner, già in uso, pubblica in `MAHMSharedMemory` sia `CPU temperature` sia `CPU power`, verificato con una lettura reale: 39,9 °C e 25,4 W. Nessun driver nostro, nessuna richiesta UAC, nessun accesso all'hardware: niente rischi con gli anti-cheat.

**Ordine fisso:** L1 → L2 → L3. Una parte alla volta; la successiva parte solo quando la precedente compila e ha i suoi test.

---

## 1. L1 — Sensori CPU da MSI Afterburner e rimozione di PawnIO (agent e installer)

### L1.1 Lettore della memoria condivisa di Afterburner

- Nuovo modulo `pc-agent/src/afterburner.rs`, sullo stesso modello della lettura di RivaTuner in `gaming.rs` (`parse_rtss_shared_mem` + `read_live_rtss`):
  - una **funzione pura** `parse_mahm(buf: &[u8]) -> Option<MahmCpu>` che lavora su un buffer di byte (testabile senza Afterburner);
  - una funzione che apre la mappatura `MAHMSharedMemory` in sola lettura (`OpenFileMappingA` + `MapViewOfFile` con `FILE_MAP_READ`), copia la parte necessaria e la passa al parser; chiude sempre handle e vista.
- **Formato** (verificato con una lettura reale sul PC dell'utente; confrontalo con `MAHMSharedMemory.h` dell'SDK di Afterburner se è installato in `C:\Program Files (x86)\MSI Afterburner\SDK\`, **solo in lettura**, senza copiare il file nel repository):
  - intestazione: `dwSignature` (offset 0), `dwVersion` (4), `dwHeaderSize` (8), `dwNumEntries` (12), `dwEntrySize` (16), `time` (20, `time_t` a 32 bit: ora dell'ultimo aggiornamento);
  - voci a partire da `dwHeaderSize`, ognuna lunga `dwEntrySize`: `szSrcName` (offset 0, 260 byte ANSI terminati da NUL, **nome inglese non tradotto**), `szSrcUnits` (260), poi nome e unità tradotti e formato consigliato, `data` come `float` a 32 bit all'offset **1300**.
- **Regole di lettura (tutte obbligatorie):**
  - firma: accetta solo `'MAHM'`. Quando Afterburner si chiude la firma cambia: memoria non valida → nessun valore;
  - limiti: `dwHeaderSize`, `dwEntrySize` (almeno 1304) e `dwNumEntries` ragionevoli (massimo 512 voci, dimensione totale ≤ 2 MB), mai letture oltre la fine della vista;
  - sensori cercati per **nome esatto** in `szSrcName`: `CPU temperature` e `CPU power` (non `CPU1 temperature` ecc.);
  - valori validi: temperatura tra 1 e 130 °C, consumo tra 0 (escluso) e 500 W. Afterburner usa un valore enorme (`FLT_MAX`) quando il dato non c'è: va scartato;
  - dati vecchi: se il campo `time` dell'intestazione è più vecchio di 10 s rispetto all'ora attuale, i valori vanno scartati (Afterburner bloccato o in pausa).
- Costo: la lettura avviene una volta per invio (0,5 s) e non deve mai bloccare l'invio dei dati alla board.

### L1.2 Uso nei dati inviati alla board

- `CpuSection` in `collectors.rs`:
  - `temp: Option<f32>` dal lettore di Afterburner;
  - nuovo `power_w: Option<f32>`;
  - entrambi con `#[serde(skip_serializing_if = "Option::is_none")]`: se il dato manca il campo **non** viene scritto (oggi `temp` viene mandato come `null`).
- La temperatura CPU continua ad alimentare il riepilogo partita (`cpu_temp_max` in `gaming.rs`) e l'avviso temperatura: verificare che funzioni con la nuova sorgente.
- Nessun cambiamento alla frequenza CPU, che resta letta da Windows come oggi.

### L1.3 Rimozione di PawnIO

Va tolto **tutto** ciò che riguarda il programma di supporto:

- `pc-agent/pawnio-helper/` (intera cartella);
- in `collectors.rs`: `PawnIOCpuTempReader`, l'avvio tramite attività pianificata (`start_helper_via_task`, `cpu_temp_task_xml`, `protected_helper_dir`, `helper_fingerprint`…) e le funzioni usate solo da lì;
- `PAWNIO_PORT` in `config.rs`; il campo `cpu_temp` della configurazione non serve più. **Una configurazione salvata dalla `v1.3.0` che contiene ancora `"cpu_temp"` deve caricarsi senza errori** (test);
- in `daemon.rs`, `main.rs`, `tray.rs`, `ui/mod.rs`, `i18n.rs`: interruttore "Temperatura CPU", voce del menu nella tray, comandi IPC e chiavi di testo relativi;
- nel comando `set_board_cfg` l'agent **non** manda più `cpu_temp`; se lo riceve in `board_state` da una board vecchia, lo ignora;
- `scripts/build-all.ps1` (passo .NET), `.github/workflows/build.yml` (setup .NET e build del programma di supporto), `installer/desk_panel.iss` (riga `[Files]` della cartella `helper`), `.gitignore` (righe di `pawnio-helper`);
- all'avvio l'agent cancella i propri file rimasti in `%APPDATA%\DeskPanelMP157`: `cpu_temp_task.id`, `cpu_temp_task.xml`, `cpu_temp_task.done`, `agent.pid` (non servono privilegi).

### L1.4 Pulizia delle installazioni precedenti (installer)

Chi ha attivato PawnIO con la `v1.3.0` ha un'attività pianificata `DeskPanel CPU Temp` (privilegi elevati) e la cartella `C:\Program Files\DeskPanelMP157\cpu-temp-helper`.

- **Difetto da correggere:** oggi `CurUninstallStepChanged` decide se pulire con `schtasks /query` **senza privilegi**, che su Windows non vede l'attività creata come amministratore (verificato sul PC dell'utente: "Impossibile trovare il file specificato" mentre l'attività esisteva). Risultato: la disinstallazione non pulisce nulla e non lo dice.
- **Nuova regola**, sia in aggiornamento (`CurStepChanged`, passo `ssPostInstall`) sia in disinstallazione: la pulizia serve se esiste la cartella `{commonpf64}\DeskPanelMP157\cpu-temp-helper` (leggibile da tutti) **oppure** il file `%APPDATA%\DeskPanelMP157\cpu_temp_task.id`. In quel caso, **una sola** richiesta UAC per: `schtasks /end` e `schtasks /delete /f` dell'attività, poi rimozione della cartella `{commonpf64}\DeskPanelMP157`.
- Se l'utente rifiuta l'UAC: l'installazione prosegue comunque, senza errori, e ci riproverà al prossimo aggiornamento o alla disinstallazione.
- Chi non ha mai attivato PawnIO non deve vedere nessuna richiesta UAC.
- In modalità silenziosa (aggiornamento dall'app) vale la stessa regola: la richiesta UAC compare solo se c'è davvero qualcosa da pulire.

### L1.5 Interfaccia dell'app

- Pagina **Sistema**, al posto dell'interruttore "Temperatura CPU": riga informativa **"Temperatura e consumo CPU"** con lo stato:
  - "Da MSI Afterburner" (pallino verde) quando arrivano i dati;
  - "Non disponibili" (pallino grigio) con il suggerimento: "Apri MSI Afterburner e attiva Temperatura CPU e Potenza CPU nella scheda Monitoraggio".
- **Panoramica**: la card CPU mostra temperatura e consumo quando ci sono ("45 °C · 25 W"), altrimenti "Temperatura non disponibile".
- Testi in italiano e inglese in `i18n.rs` (il test che controlla le traduzioni deve restare verde).
- Screenshot `--demo --dump-ui` di Sistema e Panoramica, chiaro e scuro, in entrambe le lingue → `docs/review/lotto-l/`.

### L1 — Criteri di accettazione

- Test su `parse_mahm`, con buffer costruiti nel test (niente dati copiati da Afterburner): voci valide; voce mancante; valore `FLT_MAX`; valori fuori intervallo; firma errata; intestazione con dimensioni assurde o buffer troncato (nessun panic, nessuna lettura fuori dal buffer); dati vecchi oltre 10 s; nomi simili (`CPU1 temperature`) non confusi con `CPU temperature`.
- Test di serializzazione: `temp` e `power_w` assenti dal JSON quando mancano, presenti quando ci sono.
- Test: configurazione della `v1.3.0` con `"cpu_temp": true` caricata senza errori.
- Nel repository non resta nessun riferimento a PawnIO, a `cpu_temp_helper` o a .NET, salvo la pulizia dell'installer e la cronologia nei documenti (`git grep -i pawnio` va riportato nello "Stato").
- **[da verificare]** dall'utente: con Afterburner aperto la board mostra la temperatura; chiudendo Afterburner il valore sparisce entro pochi secondi; aggiornando dalla `v1.3.0` compare una sola richiesta UAC e poi attività e cartella non esistono più.

### Stato L1

- **Cosa è stato fatto:**
  - **L1.1 (`pc-agent/src/afterburner.rs`):** creato il lettore in sola lettura della memoria condivisa `MAHMSharedMemory` di MSI Afterburner (`parse_mahm_at`, `parse_mahm`, `read_live_mahm`), verificando il formato contro `MAHMSharedMemory.h` dell'SDK locale (senza copiarlo nel repository). Controlli applicati: firma `'MAHM'` (`0x4D41_484D`), limiti intestazione/voci (`dwHeaderSize` 24..4096, `dwEntrySize >= 1304`, `dwNumEntries <= 512`, totale `<= 2 MB`), verifica della dimensione effettiva della vista tramite `VirtualQuery`, chiusura garantita di vista e handle via RAII guard (`MappedSection`), ricerca esatta di `CPU temperature` (1..130 °C) e `CPU power` (> 0..500 W), scarto di `FLT_MAX`/non-finiti e scarto dei dati più vecchi di 10 s rispetto al timestamp attuale. `[verificato in cargo test --locked]`
  - **L1.2 (`pc-agent/src/collectors.rs`, `daemon.rs`):** aggiornata `CpuSection` con `temp: Option<f32>` e `power_w: Option<f32>` entrambi con `#[serde(skip_serializing_if = "Option::is_none")]`; collegato `read_live_mahm()` in `Sampler::sample` (una lettura per invio, non bloccante) e alimentazione di `cpu_temp_max` in `GamingTracker::poll` e di `LivePreview.cpu_power_w`. `[verificato in cargo test --locked]`
  - **L1.3 (Rimozione PawnIO):** eliminata l'intera cartella `pc-agent/pawnio-helper/`, rimossi `PawnIOCpuTempReader`, l'avvio via attività pianificata, `PAWNIO_PORT`, `AgentConfig::cpu_temp` (retrocompatibilità in lettura preservata), comandi IPC/tray/UI relativi, `"cpu_temp"` in `set_board_cfg`, passo .NET in `scripts/build-all.ps1` e `.github/workflows/build.yml`, voci `.gitignore`; aggiunta `cleanup_legacy_cpu_temp_files()` all'avvio del demone per ripulire `cpu_temp_task.{id,xml,done}` e `agent.pid` in `%APPDATA%\DeskPanelMP157`. `[verificato sul PC]`
  - **L1.4 (`installer/desk_panel.iss`):** rimossa l'installazione della cartella `helper`, aggiunta `[InstallDelete]` per `{app}\helper` e nuova funzione `CleanupLegacyCpuTempHelper()` eseguita sia in aggiornamento (`CurStepChanged` / `ssPostInstall`) sia in disinstallazione (`CurUninstallStepChanged` / `usUninstall`) con una sola richiesta UAC **solo** se esistono `{commonpf64}\DeskPanelMP157\cpu-temp-helper` oppure `%APPDATA%\DeskPanelMP157\cpu_temp_task.id`. `[verificato con compilazione ISCC; esecuzione reale UAC da verificare]`
  - **L1.5 (`pc-agent/src/i18n.rs`, `pc-agent/src/ui/mod.rs`):** in *Sistema* sostituita la riga dell'interruttore con la riga informativa *"Temperatura e consumo CPU"* (*"Da MSI Afterburner"* / *"Non disponibili"* con istruzioni scheda Monitoraggio); in *Panoramica* card Processore mostra temperatura e consumo (`54 °C · 48 W`) o *"Temperatura non disponibile"*. `[verificato con --demo --dump-ui IT/EN chiaro/scuro]`
- **File toccati:**
  - `pc-agent/src/afterburner.rs` (nuovo), `pc-agent/pawnio-helper/` (eliminata intera cartella)
  - `pc-agent/src/main.rs`, `pc-agent/src/collectors.rs`, `pc-agent/src/config.rs`, `pc-agent/src/daemon.rs`, `pc-agent/src/tray.rs`, `pc-agent/src/i18n.rs`, `pc-agent/src/ui/mod.rs`
  - `installer/desk_panel.iss`, `scripts/build-all.ps1`, `.github/workflows/build.yml`, `.gitignore`
  - `docs/review/lotto-l/` (`app_overview_{it,en}_{light,dark}.png`, `app_system_{it,en}_{light,dark}.png`), `docs/piano-v1.3.1.md`
- **Test aggiunti ed esito:**
  - `[verificato sul PC]` `cargo test --locked --manifest-path pc-agent\Cargo.toml`: **53/53 verdi**, **0 warning** (inclusi 7 test in `afterburner.rs`: `parses_valid_cpu_temperature_and_power`, `handles_missing_sensor_or_only_one_present`, `discards_flt_max_and_out_of_range_values`, `rejects_invalid_signatures`, `rejects_absurd_header_or_truncated_buffer_without_panic`, `rejects_stale_data_over_10_seconds`, `ignores_similar_sensor_names`; `collectors::tests::cpu_section_omits_temp_and_power_when_none`; `config::tests::loads_v130_config_with_legacy_cpu_temp_field`).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` `cargo test --locked --manifest-path pc-agent\Cargo.toml` → 53/53 verdi, 0 warning.
  - `[verificato sul PC]` `cargo build --release --locked --manifest-path pc-agent\Cargo.toml` → 0 warning.
  - `[verificato sul PC]` `ISCC.exe installer\desk_panel.iss` → `Successful compile` (`installer\DeskPanel_Setup.exe`).
  - `[verificato sul PC]` 8 screenshot `--demo --dump-ui` in `docs/review/lotto-l/` generati e ispezionati visivamente (nessun testo troncato, stati e traduzioni IT/EN corretti).
- **`git grep -i pawnio` a fine L1:** nessun riferimento in `pc-agent/`, `installer/`, `scripts/`, `.github/` o `.gitignore`; restano solo i riferimenti nel firmware `firmware/` (da rimuovere in L2), nei documenti storici (`README*.md`, `docs/piano-lotti-G-K.md`, `docs/progetto-dashboard-mp157.md`, `docs/prompt-lotti-G-K.md`, da aggiornare in L3 dove previsto).
- **Limiti noti / punti `[da verificare]`:**
  - `[da verificare]` Lettura reale da MSI Afterburner aperto (temperatura + consumo sulla board, sparizione entro ~10 s alla chiusura di Afterburner).
  - `[da verificare]` Aggiornamento reale dalla `v1.3.0` con PawnIO precedentemente attivato (singola UAC e rimozione effettiva di `DeskPanel CPU Temp` e `C:\Program Files\DeskPanelMP157`).
- **Istantanea `git write-tree`:** `8b46b75f587e749f1b51349c665808bf76013c38` (albero completo di fine L1 prima dell'inserimento di questo riepilogo).

---

## 2. L2 — Consumo CPU sulla board

### L2.1 Protocollo

- Nuovo campo facoltativo `power_w` (watt, numero) nel blocco `cpu` delle metriche, con lo stesso nome già usato nel blocco `gpu`:
  ```json
  "cpu": {"load": 3.2, "freq_mhz": 4200, "temp": 39.9, "power_w": 25.4, "cores": [7, 9, 3]}
  ```
- `temp` e `power_w` possono mancare. Il comando `set_board_cfg` perde il campo `cpu_temp`, e la board lo ignora se arriva da un agent vecchio.
- Aggiornare la sezione 3.2 di `docs/progetto-dashboard-mp157.md`.
- **Compatibilità**, da riportare nello "Stato":

| Agent | Board | Risultato atteso |
|---|---|---|
| `1.3.1` | `1.3.1` | temperatura e consumo CPU visibili |
| `1.3.1` | `1.3.0` | la board ignora `power_w` e mostra la temperatura; la riga PawnIO nelle impostazioni della board resta ma non ha effetto |
| `1.3.0` | `1.3.1` | nessun `power_w`; la board si comporta come oggi |

### L2.2 Firmware

- `protocol.h`: `float cpu_power_w; bool has_cpu_power;` nella struttura delle metriche.
- `protocol.c`: lettura di `power_w` nel blocco `cpu`, come per la GPU; valore accettato solo se `0 < W ≤ 500`, altrimenti `has_cpu_power = false`.
- **Home**, card CPU, riga in basso, con le stesse regole della card GPU:
  - frequenza e consumo: `4200 MHz · 25 W`;
  - solo consumo: `25 W`;
  - nessuno dei due: `— MHz`, come oggi.
- **Gaming**: se la card CPU ha una riga secondaria analoga a quella della GPU (`gam_gpu_sub`), stessa regola; altrimenti nessun cambiamento. Nessun testo deve uscire dalla card: controllo con gli screenshot.
- **Dettaglio CPU**: solo se c'è spazio senza toccare l'impaginazione; altrimenti nessun cambiamento (decisione e motivo nello "Stato").
- **Rimozione della riga PawnIO dalle impostazioni della board**: `set_btn_pawnio` e le etichette collegate in `ui_shell.c`, `STR_SET_PAWNIO` e `STR_SET_PAWNIO_NOTE` in `ui_i18n.{h,c}`, `cpu_temp` in `board_state`. `cpu_temp_opt` in `settings.{h,c}`: il file delle impostazioni scritto dalla `v1.3.0` deve caricarsi senza errori. Va bene ignorare la chiave in lettura e smettere di scriverla.
- Dati `--demo`: aggiungere un consumo CPU realistico (es. 45–65 W) per gli screenshot.
- Screenshot `--demo --dump-screenshots` di Home e Gaming, chiaro e scuro, e della pagina impostazioni della board senza la riga PawnIO → `docs/review/lotto-l/`.

### L2 — Criteri di accettazione

- Nuovo test host `firmware/tests/test_protocol_cpu.c` (aggiunto a `CMakeLists.txt`):
  - `power_w` presente, assente, zero, negativo, oltre 500;
  - `temp` assente;
  - testo della riga in basso della card CPU nei tre casi; se serve, estrarre la scelta del testo in una funzione pura testabile.
- Tutti i test firmware verdi, anche in WSL con `-fsanitize=address,undefined`.
- 0 warning su simulatore Win32 e binario ARM.

### Stato L2

- **Cosa è stato fatto:**
  - **L2.1 (Protocollo e compatibilità):** aggiunti `cpu_power_w` e `has_cpu_power` in `dp_metrics_t` (`firmware/src/protocol.{h,c}`) con validazione `0 < W <= 500`; rimosso `cpu_temp` da `dp_board_cfg_cmd_t` e da `board_state` (se arriva da un agent `1.3.0` viene ignorato in lettura); aggiornata la sezione 3.2 di `docs/progetto-dashboard-mp157.md`. `[verificato in test_protocol_cpu]`
  - **L2.2 (UI board e rimozione PawnIO):**
    - Estratta la funzione pura `dp_format_cpu_footer()` (`protocol.{h,c}`) e usata nella card CPU della Home (`ui_home.c`): frequenza + consumo (`4200 MHz · 25 W`), solo frequenza (`4200 MHz`), solo consumo (`25 W`), nessuno dei due (`— MHz`). `[verificato in test_protocol_cpu e screenshot]`
    - **Gaming:** nessun cambiamento alla card CPU di Gaming perché la riga secondaria `gam_gpu_sub` sulla GPU corrisponde nella card CPU a `gam_cpu_ram` (`RAM 10.4 GB`), non a una riga frequenza/potenza.
    - **Dettaglio CPU:** aggiunto il consumo `%.0f W` nella riga `det_sub_stats` (larga 408 px, es. `4150 MHz · 50 W · Min 8% · Media 24% · Picco 36%`) senza toccare l'impaginazione né aggiungere widget. `[verificato in screenshot board_cpu_detail_light.png]`
    - **Impostazioni board & persistenza:** rimossa la riga PawnIO (`set_btn_pawnio`, `STR_SET_PAWNIO`, `STR_SET_PAWNIO_NOTE` in `ui_shell.c` e `ui_i18n.{h,c}`), riallineati i controlli *Tasto USER1* e *Stato Board*, rimossa `cpu_temp_opt` da `settings.{h,c}` (i file `desk_panel.cfg` della `v1.3.0` con `cpu_temp_opt=1` continuano a caricarsi senza errori). Aggiunto consumo demo realistico in `generate_demo_sample()` (`54 ± 8 W`) e snapshot `p4_home_dark.bmp` in `main.c`. `[verificato con --demo --dump-screenshots]`
- **Compatibilità:**

| Agent | Board | Risultato |
|---|---|---|
| `1.3.1` | `1.3.1` | temperatura e consumo CPU visibili su Home e Dettaglio CPU `[da verificare su hardware]` |
| `1.3.1` | `1.3.0` | la board `1.3.0` ignora `power_w` e mostra la temperatura; la riga PawnIO nelle impostazioni board resta ma non ha effetto sull'agent `1.3.1` |
| `1.3.0` | `1.3.1` | nessun `power_w`; la board `1.3.1` ignora `cpu_temp` in `set_board_cfg` e mostra `— MHz` / `freq MHz` come prima |

- **File toccati:**
  - `firmware/src/protocol.h`, `firmware/src/protocol.c`, `firmware/src/ui_home.c`, `firmware/src/ui_shell.c`, `firmware/src/settings.h`, `firmware/src/settings.c`, `firmware/src/ui_i18n.h`, `firmware/src/ui_i18n.c`, `firmware/src/main.c`, `firmware/CMakeLists.txt`
  - `firmware/tests/test_protocol_cpu.c` (nuovo), `firmware/dist/desk_panel`
  - `docs/progetto-dashboard-mp157.md` (sez. 3.2), `docs/review/lotto-l/` (`board_home_{light,dark}.png`, `board_gaming_{light,dark}.png`, `board_settings_light.png`, `board_cpu_detail_light.png`), `docs/piano-v1.3.1.md`
- **Test aggiunti ed esito:**
  - `[verificato su Win32 e WSL ASan/UBSan]` `test_protocol_cpu` (**3/3 passed**, 0 warning): `power_w` valido, assente, `0`, negativo, `> 500`, `temp` assente, `set_board_cfg` legacy con `cpu_temp`, tutti i casi di `dp_format_cpu_footer()`.
  - `[verificato su Win32 e WSL ASan/UBSan]` Tutti gli altri 6 test host firmware verdi: `test_board_setup`, `test_drm_clip`, `test_gaming_summary` (`3/3`), `test_notify` (`2/2`), `test_pc_select` (`4/4`), `test_net_multi_pc` (`11/11`), 0 errori dai sanitizer.
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` `cmake --build firmware\build` (simulatore Win32 + 7 test C): **0 warning**.
  - `[verificato in WSL]` Cross-compilazione ARM statica (`firmware/dist/desk_panel`, `1.3M`): **0 warning**.
  - `[verificato sul PC]` 6 screenshot `--demo --dump-screenshots` convertiti in PNG in `docs/review/lotto-l/` e ispezionati visivamente (nessun testo troncato, consumi CPU e impostazioni senza PawnIO corretti).
- **Limiti noti / punti `[da verificare]`:**
  - `[da verificare]` Visualizzazione reale di temperatura e consumo CPU sulla STM32MP157F-DK2 in Home e Dettaglio CPU con agent `1.3.1` e MSI Afterburner aperto.
- **Istantanea `git write-tree`:** `66a5a7843c15961880399465e677a06976cac3a2` (albero completo di fine L2 prima dell'inserimento di questo riepilogo).

---

## 3. L3 — Correzioni, documentazione e versione

### L3.1 Correzioni dalla code review della `v1.3.0` (sezione 9.3 di `docs/piano-lotti-G-K.md`)

- `notifications.rs`: il percorso di `wpndatabase.db` nell'URI SQLite va **codificato**: `%` → `%25`, `?` → `%3F`, `#` → `%23`, spazio → `%20`, barre rovesciate → `/`. Test con un percorso che contiene spazio, `#` e `%`.

### L3.2 Documentazione

- `README.md` e `README.it.md`:
  - la rete USB su CN7 è **CDC-NCM**, non RNDIS;
  - temperatura e consumo CPU richiedono **MSI Afterburner** aperto con quei sensori attivi nella scheda Monitoraggio; togliere ogni riferimento a PawnIO e a .NET (anche tra i requisiti di compilazione);
  - **console seriale**: sull'immagine pubblica `root` non ha una password utilizzabile finché non se ne imposta una con la procedura guidata (passo SSH), quindi dalla seriale non si entra. È voluto;
  - spegnere SSH dalla pagina Sistema ferma Dropbear ma lascia impostata la password di `root`.
- `docs/progetto-dashboard-mp157.md`: sezione 3.2 (L2.1), dove si parla di temperatura CPU e PawnIO, sezione 8 con un rimando a questo piano, sezione 9 con le idee rimandate (vedi sotto).

### L3.3 Versione

- `1.3.1` in `firmware/src/settings.h`, `pc-agent/Cargo.toml` e `Cargo.lock` (solo il pacchetto `desk_panel_agent`), `installer/desk_panel.iss`, README.
- Build complete: `.\scripts\build-all.ps1 -BuildArm`, poi `.\scripts\build-buildroot.ps1` (immagine pubblica, **senza** `-WifiSsid`, `-WifiPsk`, `-SshPassword`).

### L3 — Criteri di accettazione

- `cargo test --locked` e tutti i test firmware verdi; 0 warning ovunque.
- Lo zip pubblico `DeskPanel-MP157-Buildroot-v1.3.1.zip` controllato come per la `v1.3.0`: niente configurazione Wi-Fi, niente flag SSH, `root:*`, `DROPBEAR_ARGS=""`.

### Stato L3

- **Cosa è stato fatto:**
  - **L3.1 (`pc-agent/src/notifications.rs`):** aggiunta la funzione pura `sqlite_file_uri(path: &Path) -> String` che sostituisce `\` → `/` e codifica `%` → `%25`, `?` → `%3F`, `#` → `%23`, spazio → `%20` in un solo passaggio prima di costruire `file:///...?mode=ro&immutable=0`, usata da `wpndatabase_uri()`. `[verificato in cargo test --locked]`
  - **L3.2 (`README.md`, `README.it.md`, `docs/progetto-dashboard-mp157.md`):**
    - Aggiornati `README.md` e `README.it.md`: badge `v1.3.1` verso `docs/piano-v1.3.1.md`, rete USB `CN7` corretta in **CDC-NCM**, rimossi tutti i riferimenti a PawnIO / `pawnio-helper` / `.NET 8 SDK` (incluso diagramma Mermaid, struttura repository e prerequisiti di compilazione), documentata la lettura da **MSI Afterburner** (scheda Monitoraggio con Temperatura CPU e Potenza CPU attive), aggiunte le note sulla console seriale (`root` bloccato finché non impostato nel passo SSH del wizard) e sullo spegnimento di SSH dalla pagina Sistema (ferma Dropbear mantenendo la password `root` impostata).
    - Aggiornato `docs/progetto-dashboard-mp157.md`: testata e sezioni 1, 2.3, 2.5, 3, 3.1, 3.2, 3.4, 4.3, sezione 8 con rimando a `docs/piano-v1.3.1.md`, sezione 9 con verifica hardware `v1.3.1` e le 3 idee rimandate dalla sezione 4 di questo piano.
  - **L3.3 (Versione `1.3.1` e build complete):** portata la versione a `1.3.1` in `firmware/src/settings.h`, `pc-agent/Cargo.toml`, `pc-agent/Cargo.lock` (solo `desk_panel_agent`), `installer/desk_panel.iss`, `README.md`, `README.it.md`. Eseguite le build complete `.\scripts\build-all.ps1 -BuildArm` e `.\scripts\build-buildroot.ps1` (immagine pubblica).
- **File toccati:**
  - `pc-agent/src/notifications.rs`, `pc-agent/Cargo.toml`, `pc-agent/Cargo.lock`
  - `firmware/src/settings.h`, `firmware/dist/desk_panel`
  - `installer/desk_panel.iss`, `README.md`, `README.it.md`, `docs/progetto-dashboard-mp157.md`, `docs/piano-v1.3.1.md`
- **Test aggiunti ed esito:**
  - `[verificato sul PC]` `notifications::tests::sqlite_file_uri_encodes_special_path_characters` (`cargo test --locked`: **54/54 verdi**, 0 warning).
  - `[verificato su Win32 e WSL ASan/UBSan]` Tutti i 7 test host C verdi dopo l'aggiornamento a `1.3.1` (`test_protocol_cpu` 3/3, `test_board_setup`, `test_drm_clip`, `test_gaming_summary` 3/3, `test_notify` 2/2, `test_pc_select` 4/4, `test_net_multi_pc` 11/11).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC + WSL]` `.\scripts\build-all.ps1 -BuildArm`: **0 warning** su binario ARM statico (`firmware/dist/desk_panel`, SHA-256 `09b200faaac5f56d9a17bc4eed57e940753dd9504ca5e58a4e766e2de16fc0bc`), simulatore Win32 (`firmware/build/desk_panel.exe`), `cargo test --locked` (54/54), `cargo build --release --locked` e installer `installer/DeskPanel_Setup.exe` (`Successful compile`).
  - `[verificato in WSL]` `.\scripts\build-buildroot.ps1` (senza `-WifiSsid`, `-WifiPsk`, `-SshPassword`): generato `buildroot/dist/DeskPanel-MP157-Buildroot-v1.3.1.zip` (**29.643.439 byte**). Ispezionato `output-dk2/images/rootfs.ext4` via `debugfs`: `/etc/wpa_supplicant/wpa_supplicant-wlan0.conf` assente, `/etc/desk_panel/ssh_enabled` assente, `/etc/shadow` con `root:*:::::::`, `/etc/default/dropbear` con `DROPBEAR_ARGS=""` (nessun `-B`), `/home/root/desk_panel/desk_panel` identico al binario `1.3.1` in `firmware/dist/desk_panel` (stesso SHA-256).
- **`git grep -i pawnio`:** nessun match in `pc-agent/`, `firmware/`, `installer/`, `scripts/`, `.github/`, `.gitignore`, `README.md` o `README.it.md`; gli unici match residui nel repository sono esclusivamente storici/documentali in `docs/` (`piano-lotti-G-K.md`, `piano-v1.3.1.md`, `progetto-dashboard-mp157.md`, `prompt-lotti-G-K.md`, `prompt-v1.3.1.md`). Analogamente `git grep -i "cpu_temp_helper\|dotnet"` restituisce solo cronologia in `docs/`.
- **Istantanea `git write-tree`:** `b4e601522ed147517a235b6df20c67ec1350570f` (albero completo di fine L3 prima dell'inserimento di questo riepilogo).

---

## 4. Fuori da questa versione (non implementare)

Da annotare nella sezione 9 del documento di progetto come idee rimandate:

- **Conferma del primo codice sullo schermo della board** ("Accettare il codice da PC-X?"), al posto della fiducia al primo uso via rete.
- **Codice di sicurezza non in chiaro** sulla LAN (challenge-response HMAC).
- **HWiNFO** come seconda sorgente per temperatura e consumo CPU, per chi non usa Afterburner.

---

## 5. Domande aperte

- **L1.1 — Verifica della dimensione reale della vista mappata in `pc-agent/src/afterburner.rs` (`VirtualQuery`):** *Scelta:* prima di leggere `total_bytes` dalla memoria mappata `MAHMSharedMemory`, `read_live_mahm()` interroga `VirtualQuery` sulla vista e rifiuta l'accesso se `total_bytes > mbi.RegionSize`. *Motivo:* impedisce qualsiasi lettura oltre la fine effettiva della vista anche se un'intestazione corrotta dichiarasse una dimensione entro i 2 MB ma più grande del file mapping reale. Scelta reversibile e senza nuove dipendenze.
- **L1.4 — Rimozione della sottocartella `{app}\helper` in `{localappdata}` (`installer/desk_panel.iss`):** *Scelta:* aggiunta la sezione `[InstallDelete]` con `Type: filesandordirs; Name: "{app}\helper"`. *Motivo:* oltre alla cartella protetta in `Program Files` e all'attività pianificata (rimosse con UAC solo se presenti), chi aggiorna da `v1.3.0` aveva la copia di staging del vecchio helper dentro `{app}\helper` in `%LOCALAPPDATA%`; `[InstallDelete]` la elimina automaticamente durante l'aggiornamento senza privilegi elevati. Scelta reversibile e innocua su nuove installazioni.

---

## 6. Rapporto finale e checklist prove hardware (`v1.3.1`)

| Parte | Contenuto principale | Istantanea `git write-tree` | Verifiche (`[verificato ...]`) | Limiti noti / `[da verificare]` |
|---|---|---|---|---|
| **L1** | Lettore `MAHMSharedMemory` (`afterburner.rs`), `CpuSection` + `power_w`, rimozione completa PawnIO/.NET, pulizia installer, UI Sistema/Panoramica | `8b46b75f587e749f1b51349c665808bf76013c38` | `cargo test --locked` 53/53 (0 warning), `cargo build --release --locked`, `ISCC.exe`, 8 PNG IT/EN | Lettura reale da Afterburner aperto/chiuso; pulizia UAC in aggiornamento dalla `v1.3.0` `[da verificare]` |
| **L2** | Campo opzionale `cpu.power_w`, `dp_format_cpu_footer`, Home & Dettaglio CPU, rimozione riga PawnIO su board, `test_protocol_cpu.c` | `66a5a7843c15961880399465e677a06976cac3a2` | 7/7 test C su Win32 + WSL ASan/UBSan (`test_protocol_cpu` 3/3), Win32 + ARM `1.3M` 0 warning, 6 PNG | Consumo CPU dal vivo sulla board STM32MP157F-DK2 `[da verificare]` |
| **L3** | Codifica URI `wpndatabase.db` (`notifications.rs`), docs (`README*`, `progetto-dashboard-mp157.md`), versione `1.3.1`, build complete & Buildroot pubblica | `b4e601522ed147517a235b6df20c67ec1350570f` | `cargo test --locked` 54/54 (0 warning), 7/7 test C (Win32 + WSL ASan), `build-all.ps1 -BuildArm`, `DeskPanel-MP157-Buildroot-v1.3.1.zip` (`29.643.439` B, `rootfs.ext4` verificato via `debugfs`) | Notifiche reali Windows con percorso utente normale e aggiornamento automatico in-app `1.3.0 → 1.3.1` `[da verificare]` |

- **Pulizia PawnIO (`git grep -i pawnio`):** 0 occorrenze in codice sorgente (`pc-agent/`, `firmware/`), installer (`installer/`), script (`scripts/`), CI (`.github/`), `.gitignore`, `README.md` e `README.it.md`; presenti solo note storiche/pianificazione in `docs/`.
- **Dipendenze nuove:** nessuna (riutilizzati `VirtualQuery` e `MEMORY_BASIC_INFORMATION` già abilitati nella feature `Win32_System_Memory` della crate `windows`).

Checklist minima delle prove dell'utente **[da verificare]**:

1. Flash della `v1.3.1` (`DeskPanel-MP157-Buildroot-v1.3.1.zip` / `buildroot\dist\flashlayout\flash.tsv`) sulla microSD personale (le impostazioni Wi-Fi, codice e SSH si rifanno con la procedura guidata via `CN7` CDC-NCM).
2. Con MSI Afterburner aperto (sensori *Temperatura CPU* e *Potenza CPU* attivi nella scheda Monitoraggio): verificare temperatura e consumo CPU in Home (card CPU), in Dettaglio CPU, in Gaming e nel riepilogo partita (`cpu_temp_max`); verificare l'avviso arancione oltre la soglia impostata.
3. Chiudendo MSI Afterburner: verificare che temperatura e consumo CPU spariscano dalla card e dall'app entro ~10 s, senza errori; riaprendolo, verificare che i valori tornino automaticamente.
4. App: verificare nella pagina *Sistema* la riga informativa *"Temperatura e consumo CPU"* con lo stato corretto nei due casi (*"Da MSI Afterburner"* vs *"Non disponibili"* con suggerimento); confermare l'assenza di qualsiasi traccia di PawnIO in app, tray e impostazioni della board.
5. Aggiornamento dall'app `1.3.0` alla `1.3.1` pubblicata (prima prova reale dell'aggiornamento automatico): consenso, installazione silenziosa, riavvio automatico dell'app; **una** richiesta UAC solo se PawnIO era stato attivato (nessuna UAC in caso contrario); poi `schtasks /query /tn "DeskPanel CPU Temp"` **da PowerShell amministratore** deve rispondere che l'attività non esiste e `C:\Program Files\DeskPanelMP157` non deve più esistere.
6. Notifiche con un percorso utente normale: verificare che continuino a funzionare come nella `v1.3.0` tramite il percorso codificato di `wpndatabase.db`.
