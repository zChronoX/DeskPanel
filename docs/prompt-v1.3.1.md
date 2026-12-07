# Prompt per l'esecuzione della `v1.3.1` (Lotto L)

> Da incollare all'agente di sviluppo (Antigravity o simile), aperto nella cartella del repository.

---

Lavori sul progetto **Desk Panel MP157**, un pannello da scrivania basato su una board **STM32MP157F-DK2**.

- **Board:** firmware in C11 + LVGL 9.2 (`firmware/`), immagine Linux Buildroot (`buildroot/`).
- **PC Windows:** agent in Rust con interfaccia egui (`pc-agent/`), installer Inno Setup (`installer/`).
- **Versione pubblicata:** `v1.3.0`, tag `v1.3.0`, commit `35c5a73` su `main`.

## Cosa devi fare

Implementare la **`v1.3.1`** descritta in `docs/piano-v1.3.1.md`: parti **L1, L2, L3**, in quest'ordine, una alla volta. Il piano è la specifica: seguilo alla lettera.

In breve:
- temperatura e consumo CPU letti dalla memoria condivisa di **MSI Afterburner**;
- rimozione completa del programma di supporto **PawnIO**, con pulizia delle installazioni precedenti;
- consumo CPU mostrato sulla board;
- piccole correzioni e documentazione.

## Prima di scrivere codice

1. Leggi per intero `docs/piano-v1.3.1.md`.
2. Leggi in `docs/piano-lotti-G-K.md` la sezione 0 (regole valide anche qui) e le sezioni 9.2, 9.3, 9.6 e 9.7 (code review e prove della `v1.3.0`, da cui nasce questo lavoro).
3. Leggi in `docs/progetto-dashboard-mp157.md` le sezioni 0, 3.2 (protocollo) e 5 (design).
4. Leggi il codice che toccherai prima di modificarlo. In particolare:
   - `pc-agent/src/gaming.rs` (`parse_rtss_shared_mem`, `read_live_rtss`): è il modello da seguire per leggere la memoria di Afterburner;
   - `pc-agent/src/collectors.rs` (`CpuSection`, `PawnIOCpuTempReader`);
   - `daemon.rs`, `tray.rs`, `ui/mod.rs`, `i18n.rs`, `config.rs`;
   - `installer/desk_panel.iss` (sezione `[Code]`);
   - `firmware/src/protocol.{h,c}`, `ui_home.c`, `ui_shell.c`, `settings.{h,c}`, `ui_i18n.{h,c}`.

## Ambiente

- Windows con PowerShell 5.1 e WSL `Ubuntu-24.04`.
- Script:
  - `scripts/build-all.ps1` (con `-BuildArm` compila anche il firmware ARM in WSL);
  - `scripts/build-buildroot.ps1` (immagine Buildroot in WSL);
  - `scripts/run-simulator.ps1`.
- Screenshot: `--demo --dump-screenshots` (simulatore) e `--demo --dump-ui` (app).
- **PowerShell 5.1:**
  - se un comando esterno scrive su stderr con `2>&1` e `$ErrorActionPreference = "Stop"`, lo script si ferma;
  - il testo passato con `|` a un programma esterno riceve in fondo `\r\n`.

  Tienine conto in ogni script che scrivi o modifichi, e scrivi gli script `.ps1` **solo in ASCII**.
- MSI Afterburner è installato sul PC dell'utente. Puoi **leggere** `C:\Program Files (x86)\MSI Afterburner\SDK\Include\MAHMSharedMemory.h`, se esiste, per confermare il formato, ma **non copiarlo** nel repository: i test usano buffer costruiti da te.

## Regole che non si discutono

1. **Git:** niente `commit`, `push`, `tag`, `reset`, `rebase`, niente release su GitHub. Puoi cancellare file e cartelle che il piano chiede di togliere (es. `pc-agent/pawnio-helper/`). A fine di ogni parte salva un'istantanea con `git add -A` + `git write-tree` e annota l'hash nella sezione "Stato". Nessun riferimento ad agenti o co-autori da nessuna parte.
2. **Niente segreti:** mai password Wi-Fi, password SSH o codici di sicurezza in file del repository, log, screenshot o output dei test. Le immagini Buildroot si compilano **senza** `-WifiSsid`, `-WifiPsk` e `-SshPassword`.
3. **Board e PC reali:**
   - non eseguire comandi sulla board e non riscriverne la SD;
   - non creare né cancellare attività pianificate, non installare né disinstallare l'app e non chiedere privilegi di amministratore sul PC dell'utente: la pulizia di PawnIO la prova l'utente;
   - **non scrivere mai un risultato come verificato se non l'hai visto davvero.** Usa **[verificato in …]** solo per ciò che hai eseguito tu (build, test, screenshot); tutto il resto è **[da verificare]** e va nella checklist finale.
4. **Fuori dal piano:** se serve qualcosa di non previsto, scrivilo in "Domande aperte" (sezione 5 del piano) con la scelta fatta e il motivo. Scegli sempre l'opzione più prudente e reversibile. **Non implementare** le idee della sezione 4 del piano.
5. **Qualità di ogni parte:**
   - 0 warning su firmware (simulatore Win32 e ARM) e agent Rust;
   - `cargo test --locked` tutto verde;
   - test firmware verdi anche in WSL con `-fsanitize=address,undefined`;
   - test nuovi per la logica nuova, come chiede il piano.
6. **Lettura della memoria di Afterburner:**
   - sola lettura;
   - nessuna lettura oltre la fine della vista;
   - handle e vista chiusi sempre, anche negli errori;
   - nessun `panic` con dati strani;
   - nessun blocco del thread che manda i dati alla board.
7. **Compatibilità:** campi nuovi del protocollo facoltativi; agent `1.3.0` con board `1.3.1` e viceversa devono continuare a funzionare. Le impostazioni salvate dalla `v1.3.0` (agent e board) devono caricarsi senza errori.
8. **Interfaccia:** rispetta la sezione 5 del documento di progetto e i pesi del font della regola 7 (sezione 0 di `docs/piano-lotti-G-K.md`). Nessun testo deve uscire dalle card; nessun valore "inventato" se esiste già un token nel tema.

## Come procedere per ogni parte

1. Rileggi la sezione della parte nel piano.
2. Implementa.
3. Compila tutto e fai girare i test.
4. Genera gli screenshot richiesti e salvali in `docs/review/lotto-l/`.
5. Compila la sezione **"Stato"** della parte nel piano:
   - cosa hai fatto;
   - file toccati;
   - test aggiunti ed esito;
   - comandi di build eseguiti ed esito;
   - limiti noti;
   - punti **[da verificare]**;
   - hash dell'istantanea.
6. Solo allora passa alla parte successiva.

## Quando fermarti e chiedere all'utente

- Una scelta del piano si rivela impossibile o pericolosa.
- Il formato reale della memoria di Afterburner (header dell'SDK) non corrisponde a quello descritto nel piano: descrivi la differenza e aspetta.
- Per verificare qualcosa servirebbero privilegi di amministratore o la board reale: spiega all'utente cosa lanciare e prosegui con il resto.

## Consegna finale

Quando L1, L2 e L3 sono fatte, completa la sezione 6 del piano:
- versione `1.3.1`;
- build complete, compresa l'immagine Buildroot pubblica;
- documento di progetto e README aggiornati;
- `git grep -i pawnio` riportato;
- **checklist delle prove sull'hardware completata**.

Poi avvisa l'utente che il lavoro è pronto per la code review.
