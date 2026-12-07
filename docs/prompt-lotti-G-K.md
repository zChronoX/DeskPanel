# Prompt per l'esecuzione dei Lotti G–K

> Da incollare all'agente di sviluppo (Antigravity o simile), aperto nella cartella del repository.

---

Lavori sul progetto **Desk Panel MP157**: un pannello da scrivania basato su una board **STM32MP157F-DK2**.

- **Board:** firmware in C11 + LVGL 9.2 (`firmware/`), immagine Linux Buildroot (`buildroot/`).
- **PC Windows:** agent in Rust con interfaccia egui (`pc-agent/`), helper .NET per la temperatura della CPU (`pc-agent/pawnio-helper/`), installer Inno Setup (`installer/`).
- **Versione pubblicata:** `v1.2.1`, commit `c10157b` su `main`.

## Cosa devi fare

Implementare i **Lotti G, H, I, J, K** descritti in `docs/piano-lotti-G-K.md`, in quest'ordine, uno alla volta. Il piano è la specifica: seguilo alla lettera.

## Prima di scrivere codice

1. Leggi per intero `docs/piano-lotti-G-K.md`.
2. Leggi `docs/progetto-dashboard-mp157.md`: almeno le sezioni 0 (regole), 1, 3 (architettura e protocollo), 5 (design), 7.1 e la parte del Lotto F nella sezione 8 (Buildroot: problemi già risolti da non reintrodurre).
3. Leggi il codice che toccherai prima di modificarlo. Il piano cita file e funzioni precisi (`net_rx.c`, `drm_disp.c`, `fw_ota.c`, `discovery_logic.rs`, `gaming.rs`, `daemon.rs`, `ui/mod.rs`, `post-build.sh`, `build-buildroot.ps1`…).

## Ambiente

- Windows con PowerShell e WSL `Ubuntu-24.04`.
- Script esistenti:
  - `scripts/build-all.ps1` (con `-BuildArm` compila anche il firmware ARM in WSL);
  - `scripts/build-buildroot.ps1` (immagine Buildroot in WSL, kernel ricompilato da solo se cambiano `linux.fragment`, device tree o defconfig);
  - `scripts/run-simulator.ps1`.
- Il simulatore Win32 e l'app hanno modalità `--demo --dump-screenshots` / `--demo --dump-ui` per generare gli screenshot.
- Se una build di Buildroot si ferma senza un errore chiaro dentro la compilazione del kernel, di solito è la RAM di WSL: rilanciala una volta prima di indagare.

## Regole che non si discutono

1. **Git:** niente `commit`, `push`, `tag`, `reset`, `rebase`, niente release su GitHub. A fine di ogni lotto salva un'istantanea con `git add -A` + `git write-tree` e annota l'hash nella sezione "Stato" del lotto. Nessun riferimento ad agenti o co-autori da nessuna parte.
2. **Niente segreti:** mai password Wi-Fi, password SSH o codici di sicurezza in file del repository, log, screenshot o output dei test. Le immagini Buildroot di prova vanno compilate **senza** `-WifiSsid`, `-WifiPsk` e `-SshPassword`, a meno che l'utente non te lo chieda.
3. **Board reale:** non eseguire comandi sulla board e non riscriverne la SD senza che l'utente te lo chieda esplicitamente in quel momento. Le prove sull'hardware le fa l'utente. **Non scrivere mai un risultato come verificato se non l'hai visto davvero.** Usa **[verificato in …]** solo per ciò che hai eseguito tu (build, test, screenshot); tutto il resto è **[da verificare]** e va nella checklist finale.
4. **Fuori dal piano:** se serve qualcosa di non previsto, scrivilo in "Domande aperte" (sezione 7 del piano) con la scelta fatta e il motivo. Scegli sempre l'opzione più prudente e reversibile. Non aggiungere funzioni non richieste.
5. **Qualità di ogni lotto:**
   - 0 warning su firmware (simulatore Win32 e ARM), agent Rust e helper .NET;
   - `cargo test --locked` tutto verde;
   - test nuovi per la logica nuova, come chiede il piano.
6. **Sicurezza sulla board:** mai `system()` o shell con stringhe concatenate. Usa `posix_spawn`/`fork+exec` con argomenti separati e percorsi fissi. Valida ogni input di rete.
7. **Compatibilità:** campi e comandi nuovi del protocollo sono opzionali. Agent vecchio con board nuova, e viceversa, deve continuare a funzionare.
8. **Interfaccia:** rispetta la sezione 5 del documento di progetto e i pesi del font indicati nel piano (regola 7 della sezione 0). Nessun valore "inventato" se esiste già un token nel tema.

## Come procedere per ogni lotto

1. Rileggi la sezione del lotto nel piano.
2. Implementa.
3. Compila tutto e fai girare i test.
4. Genera gli screenshot richiesti e salvali in `docs/review/<lotto>/`.
5. Compila la sezione **"Stato Lotto X"** nel piano:
   - cosa hai fatto;
   - file toccati;
   - test aggiunti ed esito;
   - comandi di build eseguiti ed esito;
   - dipendenze nuove;
   - limiti noti;
   - punti **[da verificare]**;
   - hash dell'istantanea.
6. Solo allora passa al lotto successivo.

## Quando fermarti e chiedere all'utente

- La prova tecnica sulle notifiche (J2) richiede operazioni con privilegi di amministratore sul PC dell'utente (installare certificati, registrare pacchetti): descrivi cosa farai e aspetta il via.
- Per completare un lotto serve una misura sulla board (Lotto H): prepara lo script, spiega all'utente come lanciarlo e lavora sul resto mentre aspetti i numeri.
- Una scelta del piano si rivela impossibile o pericolosa.

## Consegna finale

Quando tutti e cinque i lotti sono fatti, completa la sezione 6 del piano:
- versione `1.3.0`;
- build complete, compresa l'immagine Buildroot pubblica;
- documento di progetto aggiornato;
- **rapporto finale con la checklist unica delle prove sull'hardware**.

Poi avvisa l'utente che il lavoro è pronto per la code review.
