# Desk Panel MP157 — piano dei Lotti G–K

> Piano approvato il 5 dicembre 2026, dopo la release `v1.2.1`. Base di partenza: commit `c10157b` su `main`.
> Si lavora con le stesse regole del documento di progetto (`docs/progetto-dashboard-mp157.md`, sezione 0).
> Ogni lotto, finito, va descritto nella sua sezione **"Stato"** di questo file e poi rivisto con una code review.
> Ogni affermazione va marcata **[verificato …]** (dove e come) oppure **[da verificare]**.

---

## 0. Regole valide per tutti i lotti

1. **Ordine fisso:** G → H → I → J → K. Un lotto alla volta; il successivo parte solo quando il precedente compila e ha i suoi test.
2. **Nessuna modifica fuori dal piano.** Se serve qualcosa di non previsto, va scritto in **"Domande aperte"** (sezione 7) e si sceglie l'opzione più prudente e reversibile.
3. **Git:** niente `commit`, `push`, `tag`, `reset` o `rebase`. A fine lotto si salva un'istantanea con `git add -A && git write-tree` e si annota l'hash nella sezione "Stato" del lotto (come per i lotti A–E). Nessun riferimento ad agenti o co-autori.
4. **Qualità minima di ogni lotto:**
   - firmware: 0 warning con `-Wall -Wextra` su simulatore Win32 e binario ARM statico (`build-all.ps1 -BuildArm`);
   - agent: `cargo test --locked` e `cargo build --release --locked` con 0 warning;
   - helper .NET e installer: compilano;
   - Buildroot (lotti G e H): `scripts/build-buildroot.ps1` arriva a "Immagine Buildroot pronta".
5. **Compatibilità del protocollo:** campi e comandi nuovi sempre **opzionali**; un agent vecchio con una board nuova (e viceversa) deve continuare a funzionare. Ogni modifica va riportata nella sezione 3.2 del documento di progetto.
6. **Sicurezza:**
   - mai password, chiavi Wi-Fi o codici di sicurezza nei log, nel repository, nelle istantanee o nella configurazione dell'agent (tranne il codice di sicurezza, che l'agent già salva);
   - sulla board nessun comando costruito concatenando stringhe in una shell: solo `posix_spawn`/`fork+exec` con argomenti separati e percorsi fissi;
   - ogni input che arriva dalla rete va validato (lunghezza, caratteri ammessi) prima di essere usato.
7. **Interfaccia:** stile della sezione 5 del documento di progetto (vetro, un solo accento, niente emoji, aree toccabili ≥ 44 px sulla board). Pesi del font nell'app: 200 numeri grandi e titoli di pagina, 300 il resto, 400 solo "Desk Panel" ed etichette maiuscole da 11 px.
8. **Hardware:** le prove sulla board e sul PC reale le fa l'utente. Non inventare risultati: se una cosa non è stata provata, è **[da verificare]** e finisce nella checklist della sezione 6.
9. **Dipendenze nuove:** solo se necessarie e motivate nella sezione "Stato" (licenza, peso sul binario). Il firmware resta statico.
10. **Lingua:** commenti e documentazione in italiano come il resto del progetto; testi dell'interfaccia in italiano e inglese (dal Lotto I).

---

## 1. Lotto G — Prima configurazione sicura

**Obiettivo.** Chi scarica l'immagine pubblica deve poter configurare la board **senza console seriale, senza WSL e senza password vuote**: cavo USB su CN7 → l'app trova la board → imposta Wi-Fi, codice di sicurezza e (se vuole) SSH → si stacca il cavo.

### G1 — Rete USB su CN7 (Buildroot)

- Script `rootfs-overlay/etc/init.d/S30usbgadget`: `modprobe libcomposite usb_f_ncm` (e `stusb160x` se serve), gadget **CDC-NCM** via configfs, collegamento all'UDC presente in `/sys/class/udc/`.
  - ID: `idVendor 0x1d6b`, `idProduct 0x0104` (Linux Foundation, gadget composito), stringhe "Desk Panel MP157", numero di serie ricavato dall'ID univoco del SoC o dal MAC.
  - Interfaccia `usb0` con IP fisso **`192.168.7.1/24`** (stessa rete che l'agent già riconosce come "USB", vedi `link_kind()` in `discovery_logic.rs`).
- **DHCP per il PC:** abilitare `udhcpd` in BusyBox con un **fragment di configurazione nostro** (aggiunto a `BR2_PACKAGE_BUSYBOX_CONFIG_FRAGMENT_FILES`, accanto a quello ST). Intervallo `192.168.7.100–192.168.7.199`.
  - **Non** annunciare router né DNS, altrimenti Windows potrebbe mandare il traffico internet verso la board.
- Il gadget deve funzionare anche se il cavo viene collegato dopo l'avvio e scollegato/ricollegato più volte.
- Verificare nel `.config` del kernel che siano attivi (o come modulo) `USB_DWC2` in modalità dual-role/peripheral, `USB_CONFIGFS`, `USB_CONFIGFS_NCM`, `TYPEC_STUSB160X`; se manca qualcosa, aggiungerlo a `linux.fragment`.
- Windows 10/11 ha il driver NCM integrato: nessun driver da installare. **[da verificare]** che Windows assegni l'IP via DHCP e che l'agent trovi la board su `192.168.7.1`.

### G2 — Comandi di configurazione sulla board

Nuovi comandi PC → board (una riga JSON, come gli altri):

| Comando | Campi | Effetto |
|---|---|---|
| `wifi_scan` | — | La board esegue `iw dev wlan0 scan` (con `posix_spawn`) e risponde con `{"cmd":"wifi_scan_result","nets":[{"ssid":…,"dbm":…,"secure":true}]}`, SSID duplicati uniti tenendo il segnale migliore, massimo 20 reti, ordinate per segnale |
| `set_wifi` | `ssid`, `psk` | Valida e applica la rete (vedi sotto); risponde con `wifi_status` |
| `set_ssh` | `enabled`, `password` (solo se `enabled`) | Attiva/disattiva SSH e imposta la password di root |

**Autorizzazione (regola di sicurezza principale):** `wifi_scan`, `set_wifi` e `set_ssh` sono accettati **solo** se:
- la connessione arriva da `usb0` (cavo fisico), **oppure**
- il codice di sicurezza è impostato e corretto.

Senza codice e via Wi-Fi vanno rifiutati con un messaggio chiaro (`wifi_status` / `ssh_status` con `state:"error"`).

**Validazione:**
- SSID da 1 a 32 byte UTF-8, senza caratteri di controllo (in particolare niente `\n`, `\r`, `"`);
- password Wi-Fi da 8 a 63 caratteri ASCII stampabili;
- password SSH da 8 a 64 caratteri ASCII stampabili, senza `:`.

**`set_wifi`:** scrive `/etc/wpa_supplicant/wpa_supplicant-wlan0.conf` con la sola chiave PSK derivata (PBKDF2-SHA1, 4096 iterazioni, 32 byte: la stessa usata da `post-build.sh`, già verificata contro il vettore IEEE 802.11i), permessi `0600`, scrittura atomica (file temporaneo + `fsync` + `rename`), poi riavvia `S41wifi`.
- La board manda `wifi_status` con `state`: `connecting` → `connected` (con `ip`) oppure `failed` (con motivo: password errata, rete non trovata, nessun IP entro 30 s).
- La password in chiaro non va mai scritta su disco né nei log.

**`set_ssh`:**
- password impostata con `chpasswd` (applet BusyBox da abilitare nel fragment), passata via pipe su stdin;
- abilitazione con un file flag `/etc/desk_panel/ssh_enabled`;
- avvio/arresto di Dropbear. Risposta `ssh_status`.

**Su OpenSTLinux** i tre comandi rispondono `state:"unsupported"` (la configurazione lì resta quella documentata nella sezione 4 del progetto).

### G3 — SSH spento di default

- `rootfs-overlay/etc/default/dropbear`: **togliere `-B`** (niente più login con password vuota).
- Dropbear parte solo se esiste `/etc/desk_panel/ssh_enabled` (override di `S50dropbear` nell'overlay oppure controllo nello script). Immagine pubblica: file assente.
- `build-buildroot.ps1`: nuovo parametro facoltativo `-SshPassword "…"` per le build private.
  - In quel caso `post-build.sh` mette in `/etc/shadow` l'hash SHA-512 (`openssl passwd -6` sull'host WSL, password passata in base64 come per il Wi-Fi) e crea il flag.
  - Lo zip prende il nome `...-PRIVATA-...` come già succede con il Wi-Fi.
  - Senza parametro: root con password bloccata (`*`) e SSH spento.
- `post-build.sh` deve **cancellare** flag e hash ereditati da build precedenti quando il parametro non c'è (stesso problema già trovato con il file Wi-Fi: Buildroot riusa `output/target`).
- Aggiornare `deploy-board.ps1` e la documentazione: deploy via SSH solo con SSH attivo; altrimenti si usa l'OTA dall'app.

### G4 — Procedura guidata nell'app

Nuova finestra/pagina "Configura la board", 5 passi, stile della sezione 5 (card di vetro, controlli Material 3):

1. **Collega il cavo** — illustrazione semplice della board con CN7 evidenziato; stato in tempo reale: "In attesa della board…" → "Board trovata via USB (192.168.7.1)".
2. **Rete Wi-Fi** — elenco reti da `wifi_scan` (nome + barre di segnale, solo 2,4 GHz), pulsante "Aggiorna", campo password (nascosta, con occhio per mostrarla), voce "Rete nascosta…" per scrivere l'SSID a mano. "Connetti" → avanzamento con gli stati di `wifi_status`; in caso di errore il motivo e "Riprova".
3. **Codice di sicurezza** — generato automaticamente (più robusto di quello attuale: almeno 12 caratteri casuali da una fonte sicura, es. `BCryptGenRandom`, sempre ≤ 22 caratteri), mostrato con "Copia"; si può cambiare.
4. **Accesso SSH** — interruttore spento di default, testo che spiega a cosa serve ("solo per sviluppatori"); se acceso, password + conferma.
5. **Fatto** — riepilogo (rete, IP Wi-Fi, SSH sì/no) e "Ora puoi scollegare il cavo USB: la board resta collegata in Wi-Fi".

Si apre da sola quando l'agent trova una board **solo via USB e senza IP Wi-Fi**, oppure dal pulsante "Configura la board" nelle pagine Board e Sistema.

Nella pagina Sistema: riga "Accesso SSH" con stato e pulsante per cambiarlo (passa da `set_ssh`).

La password Wi-Fi e quella SSH **non** vanno salvate nella configurazione dell'agent.

### G — Criteri di accettazione

- Immagine pubblica: `/etc/default/dropbear` senza `-B`, flag SSH assente, root con password bloccata, nessun file `wpa_supplicant-wlan0.conf` (lo zip va controllato come per la `v1.2.1`).
- Test automatici:
  - validazione di SSID/password (casi limite, caratteri vietati, UTF-8 non valido);
  - PBKDF2 contro il vettore IEEE 802.11i;
  - rifiuto dei tre comandi via Wi-Fi senza codice (test host del codice di autorizzazione, senza board);
  - parser di `wifi_scan_result` / `wifi_status` / `ssh_status` lato agent.
- Screenshot della procedura guidata (tutti i passi, chiaro e scuro) con `--demo --dump-ui`.
- **[da verificare]** dall'utente: flash dell'immagine pubblica → cavo su CN7 → procedura completa → stacca il cavo → board in Wi-Fi.

### Stato Lotto G

- **Cosa è stato fatto:**
  - **G1 (Rete USB su CN7 — Buildroot):** aggiunto gadget USB **CDC-NCM** (`0x1d6b:0x0104`, *"Desk Panel MP157"*) in `buildroot/board/stm32mp157f-dk2/rootfs-overlay/etc/init.d/S30usbgadget` collegato al controller `udc` con MAC/seriale deterministici, IP statico `192.168.7.1/24` su `usb0` e server DHCP `udhcpd` supervisionato (`etc/udhcpd-usb0.conf`, intervallo `192.168.7.100–192.168.7.199`, **senza** router né DNS). Abilitati `CONFIG_UDHCPD` e `CONFIG_CHPASSWD` (SHA-512) in `buildroot/board/stm32mp157f-dk2/busybox.fragment` (registrato in `BR2_PACKAGE_BUSYBOX_CONFIG_FRAGMENT_FILES`), e fissati i moduli/opzioni DWC2 dual-role, `libcomposite`, `usb_f_ncm`, `configfs`, `stusb160x` in `linux.fragment`. `[verificato in buildroot WSL]`
  - **G2 (Comandi configurazione board):** nuovo modulo `firmware/src/board_setup.{h,c}` con `wifi_scan` (`iw dev wlan0 scan` tramite `posix_spawn`, filtro 2,4 GHz, unescape UTF-8 `\xHH`, deduplica su segnale migliore, top 20 ordinati per dBm), `set_wifi` (PBKDF2-HMAC-SHA1 4096 iterazioni 32 byte, scrittura atomica `0600` con `fsync` + `rename` su `/etc/wpa_supplicant/wpa_supplicant-wlan0.conf`, riavvio `S41wifi` via `posix_spawn`, monitor 30 s con stati `connecting`/`connected`/`failed`), e `set_ssh` (`chpasswd` via pipe stdin con `posix_spawn`, file flag `/etc/desk_panel/ssh_enabled`, avvio/stop `S50dropbear`). Autorizzazione rigorosa in `net_rx.c`: ammessi solo via `usb0` (verifica `getifaddrs()` interfaccia locale + subnet peer) oppure con token LAN valido; su OpenSTLinux rispondono `state:"unsupported"`. Esteso `dp_net_send_cmd` a 4096 byte e aggiunti `wifi_ip` + `ssh_enabled` opzionali in `board_diag`. Aggiornato `S41wifi` per portare `wlan0` UP anche senza file `wpa_supplicant-wlan0.conf` (per `iw scan` sull'immagine pubblica). `[verificato su host Win32 e WSL ASan/UBSan]`
  - **G3 (SSH spento di default):** rimosso `-B` da `rootfs-overlay/etc/default/dropbear`; nuovo `S50dropbear` che avvia Dropbear solo se esiste `/etc/desk_panel/ssh_enabled`; `post-build.sh` blocca root (`*`) e rimuove il flag SSH ereditato quando non si passa `-SshPassword` in `scripts/build-buildroot.ps1` (supportate build private `-PRIVATA-ssh` / `-PRIVATA-wifi-ssh` con SHA-512 base64); aggiornato `scripts/deploy-board.ps1` con messaggio chiaro quando SSH è disattivo. `[verificato in buildroot WSL e rootfs via debugfs]`
  - **G4 (Procedura guidata e controllo SSH nell'app PC):** nuovo modulo `pc-agent/src/board_setup.rs` (parser messaggi, validatori, `generate_secure_token()` con `BCryptGenRandom` da 17 caratteri `DP-...`, `should_auto_open_wizard()`); nuova vista **"Configura la board"** a 5 passi in `pc-agent/src/ui/mod.rs` (diagramma CN7, scansione Wi-Fi 2,4 GHz + rete nascosta, codice sicuro copiabile/modificabile, toggle SSH spento di default + conferma password, riepilogo finale), apertura automatica solo via USB senza IP Wi-Fi e pulsanti nelle pagine Board e Sistema; riga **"Accesso SSH"** con stato live e editor inline in Sistema; CLI `--wizard` / `--wizard-step`. Nessuna password Wi-Fi/SSH salvata su disco o nei log. `[verificato sul PC con --dump-ui]`
- **File toccati:**
  - `buildroot/board/stm32mp157f-dk2/busybox.fragment` (nuovo), `linux.fragment`, `post-build.sh`, `rootfs-overlay/etc/default/dropbear`, `rootfs-overlay/etc/udhcpd-usb0.conf` (nuovo), `rootfs-overlay/etc/init.d/S30usbgadget` (nuovo), `rootfs-overlay/etc/init.d/S41wifi`, `rootfs-overlay/etc/init.d/S50dropbear` (nuovo)
  - `buildroot/configs/desk_panel_stm32mp157f_dk2_defconfig`
  - `firmware/CMakeLists.txt`, `firmware/dist/desk_panel`, `firmware/src/board_setup.h` (nuovo), `firmware/src/board_setup.c` (nuovo), `firmware/src/net_rx.c`, `firmware/src/settings.h`, `firmware/src/settings.c`, `firmware/src/ui_shell.c`, `firmware/tests/test_board_setup.c` (nuovo)
  - `pc-agent/Cargo.toml`, `pc-agent/src/board_setup.rs` (nuovo), `pc-agent/src/config.rs`, `pc-agent/src/daemon.rs`, `pc-agent/src/main.rs`, `pc-agent/src/ui/icons.rs`, `pc-agent/src/ui/mod.rs`
  - `scripts/build-buildroot.ps1`, `scripts/deploy-board.ps1`
  - `docs/progetto-dashboard-mp157.md`, `docs/piano-lotti-G-K.md`, `docs/review/lotto-g/` (13 screenshot PNG)
- **Test aggiunti ed esito:**
  - `[verificato sul PC e in WSL]` `firmware/tests/test_board_setup.c` (`.\firmware\build\test_board_setup.exe` e in WSL `gcc -Wall -Wextra -Werror -fsanitize=address,undefined`): validazione SSID/PSK/SSH (casi limite, caratteri vietati, UTF-8 non valido), PBKDF2-HMAC-SHA1 contro vettore IEEE 802.11i, parsing scan `iw`, autorizzazione `usb0` vs Wi-Fi con/senza token — tutti verdi.
  - `[verificato sul PC]` `cargo test --locked --manifest-path pc-agent\Cargo.toml`: 25/25 test verdi (inclusi parser `wifi_scan_result`, `wifi_status`, `ssh_status`, validatori, `generate_secure_token()`, `should_auto_open_wizard()`).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` Simulatore Win32 + `test_board_setup.exe` (`cmake --build firmware\build`): 0 warning.
  - `[verificato in WSL]` Binario ARM statico `firmware/dist/desk_panel` (`arm-linux-gnueabihf-gcc`, 1,2 MB): 0 warning.
  - `[verificato sul PC]` `cargo test --locked --manifest-path pc-agent\Cargo.toml` (25/25) e `cargo build --release --locked --manifest-path pc-agent\Cargo.toml`: 0 warning.
  - `[verificato sul PC]` `dotnet build pc-agent\pawnio-helper\cpu_temp_helper.csproj -c Release --no-restore --nologo`: 0 warning, 0 errori.
  - `[verificato sul PC]` `ISCC.exe installer\desk_panel.iss` → `installer\DeskPanel_Setup.exe`: OK.
  - `[verificato in WSL]` `.\scripts\build-buildroot.ps1` (immagine pubblica senza `-WifiSsid`, `-WifiPsk`, `-SshPassword`) → `buildroot/dist/DeskPanel-MP157-Buildroot-v1.2.1.zip` (29.630.824 byte); rootfs `output-dk2/images/rootfs.ext4` ispezionato via `debugfs`: `DROPBEAR_ARGS=""` (senza `-B`), `root:*:::::::` in `/etc/shadow`, `/etc/desk_panel/ssh_enabled` assente, `wpa_supplicant-wlan0.conf` assente, presenti `udhcpd`, `chpasswd`, `S30usbgadget`, `S50dropbear`, `/etc/udhcpd-usb0.conf`.
  - `[verificato sul PC]` Screenshot `--demo --dump-ui`: 13 PNG in `docs/review/lotto-g/` (`wizard_step1..5_{light,dark}.png`, `page_board_light.png`, `page_system_{light,dark}.png`).
- **Dipendenze nuove:** nessuna crate o libreria esterna aggiunta (`Cargo.lock` invariato; attivata la feature `Win32_Security_Cryptography` nella crate `windows = "0.58"` già presente per `BCryptGenRandom`). Firmware statico invariato.
- **Limiti noti:** su OpenSTLinux `wifi_scan`, `set_wifi` e `set_ssh` rispondono `state:"unsupported"`; negoziazione NCM/DHCP con Windows 10/11 e associazione Wi-Fi reale non verificabili senza hardware.
- **Punti `[da verificare]` (hardware):**
  - Flash dell'immagine pubblica Buildroot su microSD → cavo dati su CN7 → verifica IP DHCP Windows (`192.168.7.x`) senza gateway né DNS e discovery su `192.168.7.1`.
  - Apertura automatica della procedura guidata (solo USB senza `wifi_ip`), scansione reti 2,4 GHz, salvataggio Wi-Fi + codice di sicurezza + eventuale SSH.
  - Scollegamento del cavo USB e continuità connessione Wi-Fi; scollegamento/ricollegamento ripetuto del cavo USB.
- **Istantanea `git write-tree`:** `3b6ed197528b6b7fcee3eb57c96ed96954338517` (albero completo di fine Lotto G prima dell'inserimento dell'hash stesso in questo file).

---

## 2. Lotto H — CPU della board

**Situazione attuale (verificata nel codice il 5 dicembre).**
- Il firmware usa già la modalità **parziale** di LVGL (`LV_DISPLAY_RENDER_MODE_PARTIAL`, due buffer di `DP_DRM_BUF_LINES` righe) e ruota con `lv_draw_sw_rotate` **solo le aree invalidate**: la rotazione dell'intero schermo non è la causa.
- Consumo misurato: 27% di un core su OpenSTLinux (Home, agent a 0,5 s, 13% in kernel), 18–20% su Buildroot (pagina Board dell'app). Formato colore XRGB8888.

**Sospetti da verificare con le misure, nell'ordine:**
1. `DRM_IOCTL_MODE_DIRTYFB` chiamato a ogni frame **senza rettangoli** (`num_clips = 0`): per molti driver significa "tutto lo schermo è cambiato". Probabile causa del tempo in kernel.
2. Aree invalidate più grandi del necessario a ogni aggiornamento dati (etichette dentro card di vetro con ombra, grafici e sparkline ridisegnati interi, arc dei gauge).
3. Costo delle ombre e dei pannelli semitrasparenti (cache delle ombre di LVGL non configurata).
4. Frequenza di aggiornamento più alta del necessario per elementi lenti (meteo, uptime, grafici).

### H1 — Misure prima di toccare il codice

- Modalità diagnostica con variabile d'ambiente `DESK_PANEL_PERF=1`: ogni 5 s scrive su stderr frame disegnati, pixel invalidati, numero di flush, tempo medio di render e di flush, tempo in `DIRTYFB`. Spenta di default, costo nullo quando è spenta.
- Script `scripts/measure-board.ps1 <IP>` (via SSH, quindi con SSH attivo dal Lotto G): CPU di `desk_panel` su 30 s da `/proc/<pid>/stat` (stesso metodo del Lotto 0), `free -m`, temperatura SoC, output della modalità diagnostica.
- **Tabella "prima"** per Home, Musica (brano in riproduzione), Meteo, Gaming, Orologio ambient, con agent collegato a 0,5 s. Le misure sulla board le fa l'utente con lo script; nel frattempo l'analisi si fa sul simulatore.

### H2 — Ottimizzazioni (solo quelle che le misure giustificano)

- `DIRTYFB` con i rettangoli realmente aggiornati, già ruotati nelle coordinate del pannello (unione per frame, massimo 16 rettangoli, altrimenti uno solo che li contiene). Se il driver non richiede `DIRTYFB` (pannello DSI in video mode), valutare di non chiamarlo; decisione documentata con la misura.
- Nessuna invalidazione se il valore mostrato non cambia (`set_label_if_diff` ovunque, arc/barre solo se il valore cambia di almeno 1 unità visibile).
- Grafici e sparkline: aggiornamento a 1 Hz e solo del punto nuovo dove LVGL lo permette.
- Cache di LVGL dimensionata (`LV_DRAW_SW_SHADOW_CACHE_SIZE`, `LV_DRAW_SW_CIRCLE_CACHE_SIZE`) con verifica della RAM.
- Formato RGB565 **solo** se le misure mostrano un guadagno grande e una foto del pannello non mostra bande nei gradienti; altrimenti resta XRGB8888.

### H — Criteri di accettazione

- Obiettivo: **Home ≤ 15% di un core** in media con agent a 0,5 s, senza differenze visibili (foto prima/dopo nelle stesse condizioni).
- Nessuna schermata sopra il 25%.
- RAM del processo ≤ 50 MB.
- Tabella "prima/dopo" nella sezione "Stato".
- Se l'obiettivo non viene raggiunto, si documentano le cause trovate e i numeri reali: niente ottimizzazioni speculative.

### Stato Lotto H

- **Cosa è stato fatto:**
  - **H1 (Diagnostica `DESK_PANEL_PERF=1` e script misura board):** aggiunto modulo `firmware/src/perf_diag.{h,c}` (attivo solo con `DESK_PANEL_PERF=1`, costo nullo quando spento): ogni 5 s stampa su `stderr` schermata, frame renderizzati, flush, pixel invalidati totali/medi, tempo medio di render/draw/flush e tempo/clip di `DRM_IOCTL_MODE_DIRTYFB`. Aggiunta opzione diagnostica `DESK_PANEL_NO_DIRTYFB=1` in `drm_disp.c` e flag CLI `--screen <nome>` / `--exit-after-ms <N>` in `main.c`. Creato script `scripts/measure-board.ps1` (SSH, campionamento `/proc/<pid>/stat` su 30 s per CPU tot/user/kernel, `VmRSS`, `free -m`, temperatura SoC e log `[perf]`).
  - **H2 (Ottimizzazioni mirate sul rendering):**
    - **`DIRTYFB` con rettangoli ruotati (`drm_clip.h`, `drm_disp.c`):** accumula le aree realmente copiate sul framebuffer fisico in coordinate già ruotate (`x1,y1` inclusivi, `x2,y2` esclusivi), scarta sotto-rettangoli contenuti, e passa fino a 16 `drm_clip_rect` a `DRM_IOCTL_MODE_DIRTYFB` (collasso al bounding box globale oltre 16).
    - **Eliminazione invalidazioni ridondanti in `ui_home.c` e `ui_shell.c`:** introdotti `set_label_if_diff`, `set_img_if_diff`, `set_arc_if_diff`, `set_bar_if_diff`, `set_slider_if_diff`, `set_flag_if_diff`, cache per colori/stati stilistici/tinte/ombre (`music_art`) e quantizzazione delle barre RAM/VRAM al 1% visibile. Risolta in `ui_shell.c` l'invalidazione periodica sull'intero schermo 800×480 di `dim_overlay` (`set_dim_overlay_state`) e limitato l'aggiornamento metriche alle sole card/viste della schermata attiva (con sincronizzazione immediata al cambio vista in `dp_ui_shell_show_screen`).
    - **Grafici 60 s a 1 Hz:** i grafici `det_chart` (CPU/GPU) e `gam_chart` (frametime) aggiornano i widget LVGL al massimo a 1 Hz (o subito all'apertura vista), continuando a raccogliere ogni campione nei ring buffer in memoria.
    - **Cache LVGL e formato colore:** verificato `firmware/lv_conf.h` (`LV_DRAW_SW_SHADOW_CACHE_SIZE 64` ≥ 52 px max e `LV_DRAW_SW_CIRCLE_CACHE_SIZE 8`); formato colore mantenuto su **XRGB8888** (nessun banding).
- **Tabella Prima / Dopo (simulatore Win32, `DESK_PANEL_PERF=1 --demo` 0,5 s, finestra 5–10 s a regime `[verificato sul simulatore Win32]`):**

| Schermata | Prima (pixel/frame · flush/5s · draw) | Dopo (pixel/frame · flush/5s · draw) | Riduzione pixel in 5 s |
|---|---|---|---|
| `home` | 319.624 · 66 · 3,47 ms (10 frame) | 13.841 · 80 · 1,04 ms (10 frame) | **−95,7%** (3.196.242 → 138.415 px) |
| `music` | 78.494 · 40 · 1,65 ms (10 frame) | 14.919 · 15 · 1,05 ms (5 frame) | **−90,5%** (784.940 → 74.595 px) |
| `weather` | 14.154 · 180 · 2,40 ms (10 frame) | 0 · 0 · 0,00 ms (0 frame a dati stabili) | **−100%** (141.540 → 0 px) |
| `gaming` | 99.483 · 101 · 2,93 ms (10 frame) | 71.170 · 83 · 2,08 ms (10 frame) | **−28,5%** (994.834 → 711.709 px) |
| `ambient` | 81.055 · 17 · 0,57 ms (10 frame) | 5.475 · 8 · 0,18 ms (8 frame) | **−94,6%** (810.557 → 43.800 px) |

- **Misure su board reale STM32MP157F-DK2:** **`[da verificare]`** tramite `.\scripts\measure-board.ps1 <IP_BOARD> -AllScreens` (e `-TestNoDirtyFb` su `home` per confermare se DSI video mode richiede `DIRTYFB`), verifica obiettivi CPU Home ≤ 15%, max schermate ≤ 25% e `VmRSS` ≤ 50 MB.
- **File toccati:**
  - `firmware/src/perf_diag.h` (nuovo), `firmware/src/perf_diag.c` (nuovo), `firmware/src/drm_clip.h` (nuovo), `firmware/src/drm_disp.c`, `firmware/src/main.c`, `firmware/src/ui_home.c`, `firmware/src/ui_shell.c`, `firmware/CMakeLists.txt`, `firmware/dist/desk_panel`, `firmware/tests/test_drm_clip.c` (nuovo)
  - `scripts/measure-board.ps1` (nuovo)
  - `docs/piano-lotti-G-K.md`, `docs/review/lotto-h/` (5 PNG: `home_light.png`, `music_dark.png`, `weather_light.png`, `gaming_dark.png`, `ambient.png`)
- **Test aggiunti ed esito:**
  - `[verificato sul PC e in WSL]` `firmware/tests/test_drm_clip.c` (`test_drm_clip.exe` Win32 + WSL `gcc -Wall -Wextra -Werror -fsanitize=address,undefined`): accumulo clip, clipping fuori/ai bordi pannello, scarto rettangoli contenuti, limite 16 rettangoli + collasso bbox al 17°, reset — tutti verdi.
  - `[verificato sul PC e in WSL]` `test_board_setup` e `cargo test --locked` (25/25) verdi.
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` Simulatore Win32 + `test_board_setup.exe` + `test_drm_clip.exe` (`cmake --build firmware\build`): 0 warning.
  - `[verificato in WSL]` Binario ARM statico `firmware/dist/desk_panel` (`arm-linux-gnueabihf-gcc`, 1,2 MB): 0 warning.
  - `[verificato sul PC]` `cargo test --locked` (25/25) e `dotnet build pc-agent\pawnio-helper\cpu_temp_helper.csproj -c Release --no-restore --nologo`: 0 warning, 0 errori.
  - `[verificato in WSL]` `.\scripts\build-buildroot.ps1` (immagine pubblica senza `-WifiSsid`, `-WifiPsk`, `-SshPassword`) → `"Immagine Buildroot pronta"` (`buildroot/dist/DeskPanel-MP157-Buildroot-v1.2.1.zip`, 29.628.306 byte).
  - `[verificato sul PC]` Screenshot `--demo --dump-screenshots` salvati e controllati in `docs/review/lotto-h/` (nessuna differenza visiva).
- **Dipendenze nuove:** nessuna.
- **Limiti noti / punti `[da verificare]`:**
  - I numeri di CPU utente/kernel su `STM32MP157F-DK2`, l'effetto reale di `DIRTYFB` con clip (`-AllScreens` e `-TestNoDirtyFb`), il `VmRSS` sul target e il confronto visivo foto prima/dopo sul pannello DSI restano `[da verificare]` sull'hardware.
- **Istantanea `git write-tree`:** `e3f3026ea8b8dcb53225ca559221858d1d365f3c` (albero completo di fine Lotto H prima dell'inserimento dell'hash stesso in questo file).

---

## 3. Lotto I — Aggiornamenti automatici e app in inglese

### I1 — Aggiornamento dell'app da GitHub

- **Controllo:**
  - all'avvio (dopo 60 s) e poi ogni 24 ore, su `https://api.github.com/repos/zChronoX/DeskPanel/releases/latest` (con `ureq`, già presente; header `User-Agent` e `Accept: application/vnd.github+json`);
  - interruttore "Controlla gli aggiornamenti" in Sistema (acceso di default) e pulsante "Controlla ora".
- **Confronto:** versione semantica numerica (`1.10.0 > 1.9.2`) tra il tag (senza la `v`) e `CARGO_PKG_VERSION`. Le pre-release vanno ignorate.
- **Asset:** `DeskPanel_Setup.exe` della release.
  - Il download va in `%TEMP%\DeskPanelMP157\update\`, con verifica SHA-256 contro il campo `digest` che l'API di GitHub fornisce per l'asset.
  - **Se `digest` manca o non corrisponde, niente installazione automatica**: si mostra solo il link alla pagina della release.
- **Installazione: sempre con il consenso dell'utente**, mai in silenzio.
  - Tray e pagina Sistema mostrano "Disponibile la versione X.Y.Z", con le note della release (testo semplice, accorciato) e il pulsante "Installa".
  - L'installer parte con `/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`; la richiesta UAC è normale.
  - L'installer va adattato perché in modalità silenziosa **riavvii l'app** a fine installazione (oggi la voce `[Run]` ha `skipifsilent`).
- **Board:** dopo l'aggiornamento dell'app, se la board ha un firmware più vecchio, la pagina Board lo mostra come oggi.
  - Nuova opzione "Aggiorna anche la board automaticamente" (spenta di default; richiede il codice di sicurezza).
  - Se attiva, l'OTA parte alla prima connessione successiva, solo se la board non è in modalità Gaming.
- Errori di rete, rate limit (HTTP 403/429) e offline non devono mai bloccare né rallentare l'invio dei dati alla board: tutto in un thread separato e supervisionato (`supervise.rs`).

### I2 — App in inglese

- Modulo `pc-agent/src/i18n.rs`: chiavi tipizzate (enum o costanti) con testo italiano e inglese. **Nessuna stringa visibile all'utente scritta direttamente** in `ui/mod.rs`, `ui/theme.rs`, `tray.rs`, `daemon.rs` (stati, errori), `collectors.rs` (nomi delle azioni predefinite).
- Lingua:
  - impostazione "Lingua dell'app": Automatica / Italiano / English;
  - Automatica = lingua dell'interfaccia di Windows (`GetUserDefaultUILanguage`): italiano se è italiano, altrimenti inglese.
- Formati: virgola decimale in italiano e punto in inglese; °C e formato 24 h restano.
- Test: ogni chiave ha entrambe le traduzioni non vuote; nessun testo supera la larghezza del suo controllo (controllo visivo con gli screenshot `--dump-ui` in entrambe le lingue).
- Installer Inno Setup: lingue italiano e inglese, scelta automatica.
- README: `README.md` in inglese (pubblico di GitHub) e `README.it.md` in italiano, con link reciproci. Contenuti allineati alla `v1.3.0`.
- La lingua della board resta un'impostazione separata (esiste già, IT/EN).

### I — Criteri di accettazione

- Test sul confronto delle versioni, sul parsing della risposta dell'API (JSON di esempio salvato nei test, compresi i casi `digest` assente e pre-release) e sulla verifica SHA-256.
- Screenshot di tutte le pagine in inglese, chiaro e scuro.
- **[da verificare]** dall'utente: aggiornamento reale da una versione installata più vecchia a una release di prova (si può usare una release *draft* o un tag di prova concordato con l'utente: **non** pubblicare release o tag di propria iniziativa).

### Stato Lotto I

- **Cosa fatto:**
  - **I1 (Aggiornamenti app da GitHub + OTA automatico opzionale della board):** creato `pc-agent/src/updater.rs` con controllo su `https://api.github.com/repos/zChronoX/DeskPanel/releases/latest` (60 s dopo l'avvio e poi ogni 24 h) tramite `ureq` in thread supervisionato (`supervise.rs`), parser `SemVer` che ignora pre-release e draft, verifica SHA-256 obbligatoria sul campo `digest` dell'asset `DeskPanel_Setup.exe`, download atomico in `%TEMP%\DeskPanelMP157\update\` e avvio dell'installer solo su click esplicito dell'utente (`/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`), oppure ripiego alla pagina release se il digest manca o fallisce. Aggiunta in *Sistema* la scheda *App e aggiornamenti* / *App & updates* (toggle controllo automatico, pulsante *Controlla ora*, stato live, note release accorciate, pulsante *Installa* / pagina release, toggle *Aggiorna anche la board automaticamente* spento di default che avvia l'OTA solo con codice LAN configurato e fuori dal Gaming) e voce dedicata nel menu Tray. Aggiornato `installer/desk_panel.iss` per riavviare l'app con `--autostart` al termine di un aggiornamento silenzioso (rimosso `skipifsilent`).
  - **I2 (App bilingue IT/EN, formati, installer e README):** creato `pc-agent/src/i18n.rs` con `AppLang::{It, En}`, rilevazione automatica della lingua UI di Windows (`GetUserDefaultUILanguage`), flag CLI `--lang <it|en>`, selettore *Lingua dell'app* / *App language* (*Automatica / Italiano / English*) in *Sistema*, formattazione numeri e velocità con virgola decimale in IT e punto in EN (`fmt_decimal`, `fmt_kbps`, `fmt_uptime`) mantenendo `°C` e formato 24 h, e localizzazione completa di `ui/mod.rs`, `ui/theme.rs`, `ui/icons.rs`, `board_setup.rs`, `tray.rs`, `daemon.rs` e `config.rs` (`default_shortcuts_for_lang`). Configurato `installer/desk_panel.iss` con italiano + inglese e scelta automatica (`ShowLanguageDialog=auto`). Creato `README.it.md` (italiano) e riscritto `README.md` (inglese) con link reciproci.
- **File toccati:**
  - `pc-agent/src/i18n.rs` (nuovo), `pc-agent/src/updater.rs` (nuovo)
  - `pc-agent/src/main.rs`, `pc-agent/src/config.rs`, `pc-agent/src/board_setup.rs`, `pc-agent/src/daemon.rs`, `pc-agent/src/tray.rs`, `pc-agent/src/discovery_logic.rs`, `pc-agent/src/ui/mod.rs`, `pc-agent/src/ui/theme.rs`, `pc-agent/src/ui/icons.rs`
  - `installer/desk_panel.iss`, `README.md`, `README.it.md` (nuovo), `docs/piano-lotti-G-K.md`, `docs/review/lotto-i/` (17 PNG: 8 pagine EN chiaro + 8 pagine EN scuro + `page_7_system_it_light.png`)
- **Test aggiunti ed esito:**
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked`: **33/33 verdi**, 0 warning (inclusi 3 test in `i18n.rs`: `every_key_has_non_empty_it_and_en`, `decimal_separator_follows_language`, `explicit_language_override_works`; e 5 test in `updater.rs`: `semver_comparison_handles_multi_digit_and_prerelease`, `parse_github_release_with_digest`, `parse_github_release_without_digest_disables_auto_install`, `parse_github_release_prerelease_ignored`, `sha256_verification_accepts_match_and_rejects_tamper`).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked` → 33/33 verdi, 0 warning.
  - `[verificato sul PC]` `cargo build --manifest-path pc-agent/Cargo.toml --release --locked` → compilato con 0 warning.
  - `[verificato sul PC]` `dotnet build pc-agent/pawnio-helper/cpu_temp_helper.csproj -c Release --no-restore` → `Avvisi: 0`, `Errori: 0`.
  - `[verificato sul PC]` `& "C:\Users\Giovanni\AppData\Local\Programs\Inno Setup 6\ISCC.exe" "installer\desk_panel.iss"` → `Successful compile`, generato `installer\DeskPanel_Setup.exe`.
  - `[verificato sul PC]` Screenshot `--demo --lang en --page 0..7 [--dark] --dump-ui` + `page_7_system_it_light.png` salvati in `docs/review/lotto-i/` e verificati visivamente (nessun testo troncato, separatori decimali e pesi font corretti).
- **Dipendenze nuove:** nessuna (riutilizzati `ureq` e `sha256_hex`).
- **Limiti noti / punti `[da verificare]`:**
  - `[da verificare]` Aggiornamento reale in-app da una versione installata più vecchia a una release di prova (`DeskPanel_Setup.exe` + `digest`, consenso utente, UAC, chiusura app e riavvio automatico `--autostart`, oltre all'eventuale OTA automatico sulla board).
  - `[da verificare]` Rilevamento automatico su Windows impostato nativamente in inglese (qui verificato tramite `--lang en` e test unitari su `resolve_app_lang`).
- **Istantanea `git write-tree`:** `cb02ae60929902d844e78c80751463da3ea91867` (albero completo di fine Lotto I prima dell'inserimento dell'hash stesso in questo file).

---

## 4. Lotto J — Riepilogo partita e notifiche

### J1 — Riepilogo partita

- **Agent (`gaming.rs`):** per ogni sessione di gioco tiene durata, FPS medi della sessione, 1% low, frametime medio, **temperatura massima** CPU e GPU, carico medio GPU.
  - Alla chiusura del gioco (stessa logica che oggi chiude la schermata Gaming) manda **una volta** il blocco `gaming_summary` con un `id` di sessione (la board ignora i duplicati).
  - Sessioni più corte di 60 s non producono riepilogo.
- **Board:**
  - card sopra la schermata corrente per 10 s (tocco o swipe per chiuderla), con: nome del gioco, durata, FPS medi, 1% low, temperature massime;
  - stile della schermata Gaming, numeri grandi a peso leggero;
  - senza RivaTuner mostra solo durata e temperature.
- **App:** interruttore "Riepilogo a fine partita" nella pagina Gaming (acceso di default), sincronizzato con la board come le altre impostazioni.
- **Design prima del codice:** tavola della card (chiaro e scuro) generata con il simulatore in `--demo --dump-screenshots`, da far approvare all'utente insieme alla code review.

### J2 — Notifiche: prima una prova tecnica

Leggere le notifiche delle altre app (`UserNotificationListener`) richiede che l'app abbia **identità di pacchetto**, e il pacchetto di identità va **firmato**. L'installer non viene firmato con un certificato a pagamento. Prima di qualsiasi interfaccia serve una **prova tecnica** in un progetto separato (`pc-agent/spikes/notifications/`, fuori dal build principale) che confronti:

| Opzione | Come | Da valutare |
|---|---|---|
| **A** | Pacchetto di identità ("packaging with external location") firmato con un **certificato creato sul PC dell'utente** durante l'installazione (chiave privata scartata subito dopo la firma), certificato aggiunto a `LocalMachine\TrustedPeople`; capability `userNotificationListener`; permesso chiesto all'utente da Windows | Funziona su Windows 10 2004+ e 11? Cosa vede l'utente? Rischi di sicurezza del certificato fidato? Disinstallazione pulita? |
| **B** | Lettura in sola lettura del database delle notifiche di Windows (`%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`, SQLite) | Interfaccia non documentata: stabilità tra versioni di Windows, lock del file, dipendenza SQLite (es. `rusqlite` con `bundled`), formato del contenuto (XML del toast) |

**Regola di decisione:**
- se A funziona in modo affidabile → A;
- altrimenti B, marcata "sperimentale" e **spenta di default**;
- se nessuna delle due è affidabile → **niente notifiche** in questo lotto. Si documenta il risultato e si consegna solo J1.

In ogni caso la sezione "Stato" deve contenere il rapporto della prova (cosa è stato provato, su quale Windows, con quale esito).

### J3 — Notifiche sulla board (solo se J2 è positivo)

- **Solo lettura:** niente risposte né tastiera.
  - Card in alto, 6 s, chiudibile con swipe verso l'alto; al massimo 3 in coda, poi si sostituisce la più vecchia.
  - Contenuto: icona generica per tipo, nome dell'app, titolo, prima riga del testo.
  - Per le chiamate (Discord, Teams…), se riconoscibili, un solo tasto "Muto microfono" che usa l'azione `mic_mute` già esistente.
- **Privacy:**
  - funzione **spenta di default**;
  - elenco delle app ammesse scelto dall'utente;
  - opzione "Mostra solo il nome dell'app";
  - niente notifiche durante la modalità notte e in Gaming (opzioni separate);
  - nessuna notifica salvata su disco, né sul PC né sulla board.
- **Protocollo:** blocco `notify` con `id`, `app`, `title`, `body` (troncati lato agent: titolo 60, testo 120 caratteri), `kind` (`message`/`call`/`other`).

### J — Criteri di accettazione

- Test su statistiche di sessione (1% low, temperature massime, sessione corta scartata), deduplica `gaming_summary`, troncamento e filtri delle notifiche.
- Tavole/screenshot per la code review.
- Rapporto della prova J2 completo.

### Stato Lotto J

- **Cosa fatto:**
  - **J1 (Riepilogo partita):**
    - Agent (`pc-agent/src/gaming.rs`, `config.rs`, `collectors.rs`, `daemon.rs`, `ui/mod.rs`, `i18n.rs`): aggiunta struttura `GamingSummary` e funzione `finalize_session_summary` che traccia per ogni sessione durata, `fps_avg`, `fps_low1` (1% low), `frametime_avg_ms`, `cpu_temp_max`, `gpu_temp_max` e `gpu_load_avg`, scartando sessioni `< 60 s` o con `id == 0`. Alla chiusura del gioco `collectors.rs` allega una sola volta il blocco opzionale `gaming_summary` (TTL 30 s, confermato da `ack_gaming_summary_sent`). Aggiunta l'opzione `gaming_summary` (acceso di default) in *Gaming* e sincronizzata via `set_board_cfg` / `board_state`.
    - Firmware (`firmware/src/protocol.{h,c}`, `settings.{h,c}`, `ui_i18n.{h,c}`, `ui_shell.{h,c}`, `main.c`): parsing di `gaming_summary`, persistenza e sync di `gaming_summary`, deduplica per `id` di sessione e card fluttuante `660x296` (`bg_opa=252`) visualizzata per 10 s sopra la schermata corrente (chiudibile con tap o swipe, numeri grandi a peso leggero, temperature in ambra sopra soglia, variante dedicata senza RivaTuner con sola durata e temperature).
  - **J2 (Rapporto prova tecnica notifiche):**
    - Prova eseguita su Windows **Build `26300.10075` (26H2)** con lo script non privilegiato `pc-agent/spikes/notifications/probe-option-b.ps1` (mentre `pc-agent/spikes/notifications/option-a/{AppxManifest.xml,run-option-a-spike.ps1}` è stato preparato senza essere eseguito per evitare operazioni amministrative/certificati sul PC host):
      - **Opzione A (Packaging with external location + `UserNotificationListener`):** richiede `makeappx.exe` e `signtool.exe` (Windows SDK `C:\Program Files (x86)\Windows Kits\10\bin`, **non presente** sulla macchina), creazione di un certificato autofirmato locale, installazione in `LocalMachine\TrustedPeople` con privilegi di amministratore e registrazione pacchetto MSIX/sparse più consenso utente Windows; inoltre espone una dipendenza di deploy più fragile alla disinstallazione/aggiornamento.
      - **Opzione B (Lettura in sola lettura di `%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`):** verificato accesso diretto in sola lettura condivisa (`direct_shared_read_ok=True`, file SQLite `1.048.576` B + WAL `3.646.232` B), presenza delle tabelle `Notification` e `NotificationHandler` con payload XML toast parsabili e disponibilità nativa di `C:\Windows\System32\winsqlite3.dll` (`True`), **zero privilegi di amministratore** e **zero nuove dipendenze Cargo** (`dlopen`/`LoadLibraryW` dinamico).
    - **Decisione (approvata dall'utente):** scelta **Opzione B**, marcata **sperimentale** e **spenta di default**.
  - **J3 (Notifiche in sola lettura sulla board, sperimentale, spenta di default):**
    - Agent (`pc-agent/src/notifications.rs`, `main.rs`, `config.rs`, `collectors.rs`, `daemon.rs`, `i18n.rs`, `ui/mod.rs`): polling in-place in sola lettura (`file:///<path>?mode=ro` via `winsqlite3.dll`, nessuna scrittura su disco), parsing XML toast (`parse_toast_xml`), mappatura nome app amichevole (`friendly_app_name`), classificazione `message`/`call`/`other` (`classify_kind`), troncamento (`title` 60 caratteri, `body` 120 caratteri con `truncate_chars`), filtro whitelist app, opzione "Mostra solo nome app" (`notify_app_only`), silenzio notte (`is_local_night_active`) e in Gaming (`notify_mute_gaming`). UI in *Sistema* con scheda *Notifiche (sperimentale)* / *Notifications (experimental)*, pillole preset (`Discord`, `Teams`, `WhatsApp`, `Telegram`, `Slack`, `Outlook`) e gestione app personalizzate.
    - Firmware (`firmware/src/notify_queue.h`, `protocol.{h,c}`, `ui_i18n.{h,c}`, `ui_shell.{h,c}`, `main.c`): coda FIFO da 3 elementi (`notify_queue.h`) con deduplica per `id` e sostituzione del più vecchio alla 4ª notifica, banner in alto `720x92` con auto-chiusura a 6 s, chiusura con tap o swipe verso l'alto, icona per tipo e unico pulsante `"Muto mic"` / `"Mute mic"` per le chiamate (usa `mic_mute`).
- **File toccati:**
  - `pc-agent/src/notifications.rs` (nuovo), `pc-agent/src/main.rs`, `pc-agent/src/config.rs`, `pc-agent/src/gaming.rs`, `pc-agent/src/collectors.rs`, `pc-agent/src/daemon.rs`, `pc-agent/src/i18n.rs`, `pc-agent/src/ui/mod.rs`
  - `pc-agent/spikes/notifications/probe-option-b.ps1` (nuovo), `pc-agent/spikes/notifications/option-a/AppxManifest.xml` (nuovo), `pc-agent/spikes/notifications/option-a/run-option-a-spike.ps1` (nuovo)
  - `firmware/src/notify_queue.h` (nuovo), `firmware/src/settings.h`, `firmware/src/settings.c`, `firmware/src/protocol.h`, `firmware/src/protocol.c`, `firmware/src/ui_i18n.h`, `firmware/src/ui_i18n.c`, `firmware/src/ui_shell.h`, `firmware/src/ui_shell.c`, `firmware/src/main.c`, `firmware/CMakeLists.txt`
  - `firmware/tests/test_gaming_summary.c` (nuovo), `firmware/tests/test_notify.c` (nuovo)
  - `firmware/dist/desk_panel`, `installer/DeskPanel_Setup.exe`, `docs/piano-lotti-G-K.md`, `docs/review/lotto-j/` (9 PNG: 3 tavole J1 `gaming_summary`, 2 tavole J3 banner notifiche `msg`/`call`, 2 UI Gaming app IT/EN, 2 UI Sistema notifiche IT/EN)
- **Test aggiunti ed esito:**
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked`: **41/41 verdi**, 0 warning (inclusi 3 nuovi test in `gaming.rs` su `finalize_session_summary` e 5 nuovi test in `notifications.rs` su XML parsing, classificazione, troncamento, filtro app/notte/gaming e deduplica).
  - `[verificato sul PC + WSL ASan/UBSan]` `test_gaming_summary` (`3/3 passed`, 0 warning), `test_notify` (`2/2 passed`, 0 warning), `test_drm_clip` (`tutti i test superati`), `test_board_setup` (`passed` su Win32).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` `cmake --build firmware/build` (simulatore Win32 + test C) → 0 warning.
  - `[verificato in WSL]` `cmake -B /tmp/build-mp157 -S firmware -G Ninja -DCMAKE_TOOLCHAIN_FILE=cmake/toolchain-mp157.cmake -DCMAKE_BUILD_TYPE=Release -DDESK_PANEL_STATIC=ON && cmake --build /tmp/build-mp157 && arm-linux-gnueabihf-strip -s -o firmware/dist/desk_panel /tmp/build-mp157/desk_panel` → 0 warning su tutti i file `src/`, binario `1.2M` aggiornato.
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked` → 41/41 verdi, 0 warning.
  - `[verificato sul PC]` `cargo build --manifest-path pc-agent/Cargo.toml --release --locked` → 0 warning.
  - `[verificato sul PC]` `dotnet build pc-agent/pawnio-helper/cpu_temp_helper.csproj -c Release --no-restore` → `Avvisi: 0`, `Errori: 0`.
  - `[verificato sul PC]` `& "C:\Users\Giovanni\AppData\Local\Programs\Inno Setup 6\ISCC.exe" "installer\desk_panel.iss"` → `Successful compile`.
  - `[verificato sul PC]` Screenshot J1+J3 (`docs/review/lotto-j/`) generati e ispezionati visivamente.
- **Dipendenze nuove:** nessuna (`winsqlite3.dll` caricata dinamicamente a runtime su Windows).
- **Limiti noti / punti `[da verificare]`:**
  - `[da verificare]` Comparsa reale della card `gaming_summary` sulla board dopo una sessione di gioco `>= 60 s` (con e senza RivaTuner), chiusura con tap/swipe e toggle *Riepilogo a fine partita* sincronizzato.
  - `[da verificare]` Ricezione notifiche reali Windows 11/10 (`Discord`, `Teams`, `WhatsApp`…) tramite lettura di `wpndatabase.db` con app aggiunte in whitelist, filtro notte/gaming, opzione "solo nome app" e pulsante "Muto mic" su chiamata reale.
  - `[da verificare]` Verifica compatibilità di `wpndatabase.db` su eventuali aggiornamenti futuri di Windows (interfaccia non documentata, per cui la funzione resta marcata *sperimentale* e spenta di default).
- **Istantanea `git write-tree`:** `093fbccef81f41d7f94be30b5b083dc41ea8eef8` (albero completo di fine Lotto J prima dell'inserimento dell'hash stesso in questo file).

---

## 5. Lotto K — Due PC insieme

**Obiettivo.** Fisso e portatile collegati alla stessa board: la board mostra un PC alla volta, scelto in automatico, con possibilità di cambiarlo a mano.

- **Board:**
  - fino a **2 agent** collegati insieme (oggi uno solo: vedi `net_rx.c`, `g_client_sock`), ciascuno identificato dal campo `host`;
  - stessa regola di inattività di 8 s per ciascuno;
  - il terzo viene rifiutato con un messaggio chiaro.
- **PC attivo**, in quest'ordine di priorità:
  1. scelta manuale (tocco sul nome del PC in Home → passa all'altro), valida finché quel PC resta collegato;
  2. PC con un gioco in primo piano (`gaming` attivo);
  3. PC usato più di recente: l'agent manda `idle_s` (secondi dall'ultimo input, `GetLastInputInfo`);
  4. PC principale scelto nelle impostazioni.

  La logica va in una **funzione pura** con test su tutti i casi.
- **PC non attivo:**
  - la board gli manda `{"cmd":"board_state","standby":true}`;
  - l'agent scende a un invio ogni 2 s e smette di raccogliere i dati pesanti (copertine, processi, RTSS);
  - torna a `standby:false` quando diventa attivo.
- **Comandi dalla board** (media, audio, shortcut, muto) solo al PC attivo. **Impostazioni** (`set_board_cfg`, OTA) accettate da entrambi, sempre con il codice di sicurezza se impostato (lo stesso codice su entrambi i PC).
- **Interfaccia:**
  - board: nome del PC attivo in Home e indicatore "2 PC" discreto quando ce ne sono due;
  - app: nella pagina Board "PC principale" (questo PC / l'altro) e lo stato dell'altro PC se collegato;
  - schermo: nessun cambio di PC a scatti (isteresi minima di 10 s sul criterio "usato più di recente").
- **Compatibilità:** un solo agent (anche vecchio) deve funzionare esattamente come oggi.

### K — Criteri di accettazione

- Test della funzione di scelta del PC attivo (tutte le combinazioni, isteresi).
- Test di rete sul simulatore con due agent collegati (connessione, cambio, disconnessione di uno dei due, terzo rifiutato).
- **[da verificare]** dall'utente con fisso e portatile reali.

### Stato Lotto K

- **Cosa fatto:**
  - **Arbitrato puro PC attivo (`firmware/src/pc_select.{h,c}`):** implementata la funzione pura `dp_pc_arb_select` con priorità a 4 livelli: (1) scelta manuale (finché quel PC resta connesso), (2) gioco in primo piano (`gaming_active`), (3) PC usato più di recente (`idle_s` inferiore con isteresi minima di `10.000 ms` `DP_PC_IDLE_HYSTERESIS_MS`), (4) `primary_pc` configurato dall'utente. Aggiunta `dp_pc_arb_manual_switch` per lo scambio manuale dal pannello.
  - **Rete multi-agent (`firmware/src/net_rx.{h,c}`, `fw_ota.c`, `board_setup.c`, `settings.{h,c}`, `protocol.{h,c}`):** sostituito il singolo `g_client_sock` con due slot indipendenti `g_slots[DP_MAX_AGENTS]` (identificati da `host`, timeout di inattività 8 s indipendente per ciascuno, sostituzione rapida di riconnessioni dallo stesso host), rifiuto del terzo collegamento con errore JSON `{"cmd":"error","code":"max_agents",...}` e chiusura immediata. Instradamento dei comandi utente (`media`, `audio`, `shortcut`, `open_web_config`, `detail_open`/`detail_close`) al solo PC attivo (`dp_net_send_cmd`), accettazione di `set_board_cfg` (incluso `primary_pc`), OTA (`dp_net_send_cmd_all`) e setup USB da entrambi gli slot con validazione token LAN, e parsing opzionale di `idle_s` (retrocompatibile con agent privi di `idle_s`).
  - **UI Board & Shell (`firmware/src/ui_home.{h,c}`, `ui_shell.{h,c}`, `main.c`):** aggiunti in Home il badge discreto `"2 PC"` e il target tocco sulla barra host in `card_clock` (`dp_ui_home_set_pc_switch_cb`) per scambiare PC con un tocco e mostrare il toast OSD `"PC: <host>"`; sincronizzazione per-slot di `board_state` (`standby: true/false`, `pc_count`, `active_pc`, `primary_pc`, `other_pc`, `other_pc_active`, `other_pc_gaming`) e `board_diag` specifico per interfaccia/slot; deduplica `gaming_summary` per coppia `(host, id)`. Aggiunti snapshot `--demo` a 2 PC (`p4_home_two_pc_light`, `p4_home_two_pc_dark`).
  - **Agent Windows & UI (`pc-agent/src/{collectors,gaming,config,daemon,i18n,ui/mod}.rs`):** aggiunta lettura `GetLastInputInfo` + `GetTickCount` (`system_idle_seconds()`) inviata come `idle_s`; supporto alla modalità standby (`standby: true`: intervallo 2 s, nessuna copertina JPEG, niente RTSS, nessuna lista processi `DetailMode::None`, nessuna notifica); ripresa immediata (`standby_wake` + reinvio copertina) su `standby: true -> false`; gestione errore `max_agents` con backoff di 5 s e segnalazione UI; comando IPC `set_primary_pc`; nuova scheda *Due PC* / *Two PCs* nella pagina *Board* (scelta *PC principale*, stato di *Questo PC* e *Altro PC*) localizzata IT/EN.
- **File toccati:**
  - `firmware/src/pc_select.h` (nuovo), `firmware/src/pc_select.c` (nuovo)
  - `firmware/src/net_rx.h`, `firmware/src/net_rx.c`, `firmware/src/protocol.h`, `firmware/src/protocol.c`, `firmware/src/settings.h`, `firmware/src/settings.c`, `firmware/src/fw_ota.c`, `firmware/src/board_setup.c`, `firmware/src/ui_home.h`, `firmware/src/ui_home.c`, `firmware/src/ui_shell.h`, `firmware/src/ui_shell.c`, `firmware/src/main.c`, `firmware/CMakeLists.txt`
  - `firmware/tests/test_pc_select.c` (nuovo), `firmware/tests/test_net_multi_pc.c` (nuovo), `firmware/tests/test_board_setup.c`
  - `pc-agent/src/collectors.rs`, `pc-agent/src/gaming.rs`, `pc-agent/src/config.rs`, `pc-agent/src/daemon.rs`, `pc-agent/src/i18n.rs`, `pc-agent/src/ui/mod.rs`, `pc-agent/src/main.rs`
  - `firmware/dist/desk_panel`, `installer/DeskPanel_Setup.exe`, `docs/piano-lotti-G-K.md`, `docs/review/lotto-k/` (4 PNG: `p4_home_two_pc_light.png`, `p4_home_two_pc_dark.png`, `app_board_two_pc_it_light.png`, `app_board_two_pc_en_dark.png`)
- **Test aggiunti ed esito:**
  - `[verificato sul PC + WSL ASan/UBSan]` `test_pc_select`: **4/4 passed**, 0 warning (tutti i 4 criteri di priorità, isteresi 10 s, decadenza scelta manuale alla disconnessione, compatibilità agent senza `idle_s`).
  - `[verificato sul PC + WSL ASan/UBSan]` `test_net_multi_pc`: **7/7 passed**, 0 warning (loopback TCP con 2 agent reali, cambio attivo automatico e manuale, comandi instradati al solo PC attivo, `set_board_cfg` dallo standby, 3° agent rifiutato con errore `max_agents`, disconnessione e fallback).
  - `[verificato sul PC]` `test_board_setup`, `test_drm_clip`, `test_gaming_summary` (`3/3`), `test_notify` (`2/2`) → tutti verdi.
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked`: **44/44 verdi**, 0 warning (inclusi `board_state_multi_pc_tracks_standby_and_wake_transition`, `metrics_packet_includes_idle_s_and_omits_standby_heavy_fields`, `standby_gaming_poll_skips_rtss_cleanly`).
- **Comandi di build eseguiti ed esito:**
  - `[verificato sul PC]` `cmake --build firmware/build` (simulatore Win32 + 6 test C) → 0 warning.
  - `[verificato in WSL]` build statica ARM `firmware/dist/desk_panel` → 0 warning sui sorgenti `src/`.
  - `[verificato sul PC]` `cargo build --manifest-path pc-agent/Cargo.toml --release --locked` → 0 warning.
  - `[verificato sul PC]` `dotnet build pc-agent/pawnio-helper/cpu_temp_helper.csproj -c Release --no-restore` → `Avvisi: 0`, `Errori: 0`.
  - `[verificato sul PC]` `& "C:\Users\Giovanni\AppData\Local\Programs\Inno Setup 6\ISCC.exe" "installer\desk_panel.iss"` → `Successful compile`.
  - `[verificato sul PC]` Screenshot `docs/review/lotto-k/` generati e ispezionati visivamente (`DESKTOP-PRO · LIVE`, pillola `2 PC`, card *Due PC* / *Two PCs*).
- **Dipendenze nuove:** nessuna (`GetLastInputInfo` e `GetTickCount` collegati via `user32`/`kernel32` già presenti).
- **Limiti noti / punti `[da verificare]`:**
  - `[da verificare]` Prova reale con **PC fisso + portatile** collegati insieme alla board (switch automatico per attività/gioco, cambio manuale con tocco su Home, standby a 2 s del PC non attivo, persistenza `primary_pc`, rifiuto del terzo client eventuale).
  - La pagina *Board* dell'app (`--dump-ui` a risoluzione di default) mostra la scheda *Due PC* scorrevole sotto le prime tre schede: nello screenshot automatico è visibile l'intestazione e la riga *PC principale*, mentre le righe *Questo PC* / *Altro PC* compaiono scorrendo in basso.
- **Istantanea `git write-tree`:** `07567d85d95203ae4a1ce18346996f0cb2213e66` (albero completo di fine Lotto K prima dell'inserimento dell'hash stesso in questo file).

---

## 6. Chiusura e consegna per la code review

1. Versione **`1.3.0`** in `firmware/src/settings.h`, `pc-agent/Cargo.toml` e `Cargo.lock` (solo il pacchetto `desk_panel_agent`), `installer/desk_panel.iss`, README.
2. Build complete:
   - `.\scripts\build-all.ps1 -BuildArm`;
   - `.\scripts\build-buildroot.ps1` (immagine pubblica, **senza** `-WifiSsid`, `-WifiPsk`, `-SshPassword`).
3. Documento di progetto aggiornato:
   - sezioni 1, 3.2 (protocollo), 4 (procedure, comprese la prima configurazione via USB e SSH);
   - sezione 8 con un rimando a questo piano;
   - sezione 9: Home Assistant, shortcut in base all'app, Timer/Pomodoro restano "coming soon".
4. **Rapporto finale** in fondo a questo file:
   - per ogni lotto: file toccati, istantanea `git write-tree`, test aggiunti ed esito, dipendenze nuove, limiti noti;
   - **checklist unica delle prove da fare sulla board e sul PC reale**, in ordine di esecuzione.
5. **Non** fare commit, tag, push o release: li fa l'utente dopo la code review.

---

## 7. Domande aperte

- **Lotto G — `wifi_ip` e `ssh_enabled` in `board_diag`:** aggiunti i due campi opzionali nel JSON `board_diag` (board → PC) oltre ai comandi `wifi_scan`/`set_wifi`/`set_ssh`. *Scelta:* renderli opzionali e solo informativi in `board_diag`. *Motivo:* l'app PC deve sapere con certezza se la board collegata via USB possiede già un IP Wi-Fi (regola G4 di apertura automatica della procedura guidata) e mostrare lo stato reale dell'accesso SSH nella pagina Sistema, restando compatibile con firmware/agent precedenti.
- **Lotto G — Interfaccia `wlan0` UP senza configurazione Wi-Fi (`S41wifi`):** sulla Buildroot pubblica `/etc/wpa_supplicant/wpa_supplicant-wlan0.conf` è assente, quindi `S41wifi` non avvia `wpa_supplicant`. *Scelta:* portare comunque `wlan0` `UP` (`ip link set wlan0 up`) all'avvio senza credenziali né `wpa_supplicant`. *Motivo:* `iw dev wlan0 scan` (G2) fallisce con `Network is down` se l'interfaccia non è UP; la scelta è reversibile e non espone credenziali né rete.

---

## 8. Rapporto finale e checklist prove hardware (`v1.3.0`)

### 8.1 Riepilogo dei Lotti G–K

| Lotto | Contenuto principale | Istantanea `git write-tree` | Test & Build (`[verificato ...]`) | Dipendenze nuove | Limiti noti |
|---|---|---|---|---|---|
| **G** | Rete USB `usb0` (`CN7`), comandi `wifi_scan`/`set_wifi`/`set_ssh`, SSH spento di default, wizard 5 passi | `3b6ed197528b6b7fcee3eb57c96ed96954338517` | `test_board_setup` (Win32 + WSL ASan), `cargo test --locked` 25/25, Buildroot pubblica v1.2.1 | Nessuna crate (solo feature `Win32_Security_Cryptography` in `windows = "0.58"`) | OpenSTLinux risponde `state:"unsupported"` su setup Wi-Fi/SSH; prova USB+Wi-Fi su board reale `[da verificare]` |
| **H** | Diagnostica `DESK_PANEL_PERF=1`, `measure-board.ps1`, `DIRTYFB` con clip ruotati (`drm_clip.h`), dedup invalidazioni LVGL | `e3f3026ea8b8dcb53225ca559221858d1d365f3c` | `test_drm_clip` (Win32 + WSL ASan), Win32/ARM 0 warning, riduzione pixel simulatore −28,5%..−100% | Nessuna | Misure CPU reali su STM32MP157F-DK2 (`-AllScreens` e `-TestNoDirtyFb`) e foto prima/dopo su DSI `[da verificare]` |
| **I** | Updater GitHub (`digest` SHA-256 + OTA board opzionale), UI app bilingue IT/EN (`i18n.rs`), installer IT/EN, `README.md` / `README.it.md` | `cb02ae60929902d844e78c80751463da3ea91867` | `cargo test --locked` 33/33 (0 warning), 17 PNG IT/EN verificati | Nessuna (riutilizzati `ureq` e `sha256_hex`) | Aggiornamento reale in-app verso release di prova e rilevamento lingua nativa Windows EN `[da verificare]` |
| **J** | Riepilogo partita `gaming_summary` (`≥ 60 s`), spike J2 (Build `26300.10075`: scelta **Opzione B**), notifiche sperimentali sola lettura off di default | `093fbccef81f41d7f94be30b5b083dc41ea8eef8` | `test_gaming_summary` 3/3, `test_notify` 2/2 (Win32 + WSL ASan), `cargo test --locked` 41/41, 9 PNG | Nessuna crate (`winsqlite3.dll` caricata dinamicamente su Windows) | `wpndatabase.db` è interfaccia non documentata Windows (funzione *sperimentale*, spenta di default); prove dal vivo `[da verificare]` |
| **K** | Supporto fino a 2 PC (`pc_select`, `net_rx`), standby 2 s, `idle_s`, rifiuto 3° client (`max_agents`), badge `2 PC` + card *Due PC* | `07567d85d95203ae4a1ce18346996f0cb2213e66` | `test_pc_select` 4/4, `test_net_multi_pc` 7/7 (Win32 + WSL ASan), `cargo test --locked` 44/44, 4 PNG | Nessuna (`GetLastInputInfo` / `GetTickCount` da `user32`/`kernel32` già collegati) | Prova reale con fisso + portatile insieme, standby 2 s e cambio manuale/automatico `[da verificare]` |

Dettaglio completo per ciascun lotto:
- **File principali creati/modificati nei lotti G–K:**
  - *Buildroot:* `buildroot/board/stm32mp157f-dk2/busybox.fragment`, `linux.fragment`, `post-build.sh`, `rootfs-overlay/etc/default/dropbear`, `rootfs-overlay/etc/udhcpd-usb0.conf`, `rootfs-overlay/etc/init.d/S30usbgadget`, `S41wifi`, `S50dropbear`, `buildroot/configs/desk_panel_stm32mp157f_dk2_defconfig`.
  - *Firmware C11 (`firmware/src/` e `firmware/tests/`):* `board_setup.{h,c}`, `perf_diag.{h,c}`, `drm_clip.h`, `notify_queue.h`, `pc_select.{h,c}`, aggiornamenti a `drm_disp.c`, `net_rx.{h,c}`, `protocol.{h,c}`, `settings.{h,c}`, `fw_ota.c`, `ui_home.{h,c}`, `ui_i18n.{h,c}`, `ui_shell.{h,c}`, `main.c`, `CMakeLists.txt`; nuovi test `test_board_setup.c`, `test_drm_clip.c`, `test_gaming_summary.c`, `test_notify.c`, `test_pc_select.c`, `test_net_multi_pc.c`.
  - *Agent Rust & Installer:* `board_setup.rs`, `i18n.rs`, `updater.rs`, `notifications.rs`, `spikes/notifications/*`, aggiornamenti a `main.rs`, `config.rs`, `collectors.rs`, `gaming.rs`, `daemon.rs`, `discovery_logic.rs`, `tray.rs`, `ui/{mod.rs,theme.rs,icons.rs}`, `Cargo.toml`, `Cargo.lock`, `installer/desk_panel.iss`.
  - *Script & Documentazione:* `scripts/build-buildroot.ps1`, `scripts/deploy-board.ps1`, `scripts/measure-board.ps1`, `README.md`, `README.it.md`, `docs/progetto-dashboard-mp157.md`, `docs/piano-lotti-G-K.md`, `docs/review/lotto-{g,h,i,j,k}/`.

### 8.2 Verifiche e build finali `v1.3.0` (`[verificato sul PC e in WSL]`)

- **Test automatici eseguiti dopo l'aggiornamento a `1.3.0`:**
  - `[verificato sul PC]` `cargo test --manifest-path pc-agent/Cargo.toml --locked`: **44/44 verdi**, 0 warning.
  - `[verificato sul PC]` Tutti i 6 test host C (`firmware/build/test_*.exe`): `test_pc_select` (`4/4 passed`), `test_net_multi_pc` (`7/7 passed`), `test_board_setup`, `test_drm_clip`, `test_gaming_summary` (`3/3 passed`), `test_notify` (`2/2 passed`).
- **Build complete `v1.3.0`:**
  - `[verificato sul PC + WSL]` `.\scripts\build-all.ps1 -BuildArm`: compila con **0 warning** simulatore Win32 (`firmware/build/desk_panel.exe`), binario ARM statico (`firmware/dist/desk_panel`, 1,3 MB), helper .NET 8 (`Avvisi: 0, Errori: 0`), agent Rust release `v1.3.0` (`pc-agent/target/release/desk_panel_agent.exe`, 0 warning) e installer bilingue (`installer/DeskPanel_Setup.exe`, `Successful compile`).
  - `[verificato in WSL]` `.\scripts\build-buildroot.ps1` (immagine **pubblica** senza `-WifiSsid`, `-WifiPsk`, `-SshPassword`): generato `buildroot/dist/DeskPanel-MP157-Buildroot-v1.3.0.zip` (**29.642.312 byte**). Verificato nel rootfs target: `DROPBEAR_ARGS=""` (nessun `-B`), `root:*:::::::`, assenti sia `/etc/desk_panel/ssh_enabled` sia `/etc/wpa_supplicant/wpa_supplicant-wlan0.conf`.
- **Istantanea finale `v1.3.0` (`git write-tree`):** `8a57e41b0a25eef476d6873d55c19570043e0173` (albero completo `v1.3.0` prima dell'inserimento dell'hash stesso in questo file; nessun `commit`, `tag`, `push` o release eseguiti).

### 8.3 Checklist unica delle prove su hardware reale e PC (`[da verificare]`)

Eseguire i controlli nell'ordine indicato sulla board **STM32MP157F-DK2** (microSD SanDisk 32 GB) e sui PC Windows reali:

1. **[da verificare — Lotto G1] Flash Buildroot pubblica `v1.3.0` & rete USB `CN7`:**
   - Impostare `SW1` su `OFF/OFF`, flashare `buildroot\dist\flashlayout\flash.tsv` via STM32CubeProgrammer, rimettere `SW1` su `ON/ON`, collegare alimentazione su `CN6` e cavo USB-C dati su `CN7`.
   - Verificare che Windows assegni un IP DHCP `192.168.7.x` senza gateway né DNS e che l'agent trovi la board su `192.168.7.1`.
   - Scollegare e ricollegare più volte il cavo USB su `CN7` dopo il boot verificando che `usb0` torni raggiungibile.
2. **[da verificare — Lotto G2/G3/G4] Prima configurazione guidata USB & sicurezza SSH:**
   - Verificare apertura automatica della procedura guidata in 5 passi (solo USB senza `wifi_ip`), scansione reti 2,4 GHz e connessione a "Powerline 1" (incluso eventuale test password errata / rete nascosta).
   - Impostare il codice di sicurezza LAN generato, lasciare SSH **spento** al primo test e verificare che `ssh root@<IP>` sia rifiutato.
   - Scollegare `CN7` mantenendo solo `CN6` e verificare continuità della connessione Wi-Fi.
   - Dalla pagina *Sistema*, provare a cambiare SSH con e senza token (senza token su Wi-Fi deve essere rifiutato), poi attivare SSH con una password di prova per abilitare le misure del punto 3.
3. **[da verificare — Lotto H] Misure CPU reali e verifica visiva `DIRTYFB`:**
   - Con SSH attivo e Home in diretta a 0,5 s, eseguire `.\scripts\measure-board.ps1 <IP_BOARD> -AllScreens` e poi `-TestNoDirtyFb` su `home`.
   - Confrontare CPU utente/kernel e `VmRSS` rispetto agli obiettivi (Home ≤ 15% di un core, tutte le schermate ≤ 25%, RSS ≤ 50 MB) e fotografare il display per confermare assenza di artefatti visivi o banding.
   - Completate le misure, spegnere di nuovo SSH dalla pagina *Sistema* se non serve per il debug quotidiano.
4. **[da verificare — Lotto I] Lingua Windows EN & aggiornamento reale in-app:**
   - Verificare avvio con lingua Windows impostata su English (`Automatic`) e cambio dinamico `Italiano ↔ English`.
   - Eseguire una prova reale di aggiornamento da una versione installata precedente verso una release *draft*/tag di prova contenente `DeskPanel_Setup.exe` + `digest` SHA-256 (consenso utente, UAC, chiusura automatica, riavvio silenzioso `--autostart` e OTA automatico opzionale della board).
5. **[da verificare — Lotto J] Riepilogo partita & notifiche sperimentali:**
   - Avviare e chiudere un gioco per ≥ 60 s (con e senza RivaTuner attivo): verificare comparsa card `gaming_summary` per 10 s, valori (durata, FPS medi, 1% low, temperature max), chiusura con tocco/swipe e interruttore *Riepilogo a fine partita*. Verifica anche su sessione < 60 s che non compaia.
   - Attivare *Notifiche (sperimentale)* da *Sistema*, autorizzare app (es. `Discord`, `Teams`, `WhatsApp`) e verificare ricezione in banner 6 s, opzione *Mostra solo il nome dell'app*, silenzio durante Notte e Gaming, swipe in alto per chiudere e pulsante *Muto mic* su chiamata vocale reale.
6. **[da verificare — Lotto K] Due PC insieme (fisso + portatile):**
   - Collegare contemporaneamente fisso e portatile alla stessa board: verificare indicatore `"2 PC"` + nome host attivo in Home e scheda *Due PC* in *Board*.
   - Verificare arbitrato automatico (lancio gioco su un PC, attività tastiera/mouse recente con isteresi ≥ 10 s, spareggio con *PC principale*), cambio manuale toccando il nome PC in Home, passaggio del PC inattivo a standby a `2 s` e ripresa immediata al risveglio.
   - Verificare disconnessione di uno dei due PC e invio dell'errore `max_agents` al tentativo di collegare un 3° client.
7. **[da verificare — Sezione 10 progetto] Prova di stabilità finale:**
   - Verifica assenza totale di crash/disconnect dopo cambio rete/riavvio PC, con la board alimentata dal solo cavo su `CN6`.

---

## 9. Code review dei Lotti G–K e correzioni prima della `v1.3.0`

Revisione indipendente del codice consegnato (snapshot finale `8a57e41b…`), con build e test rifatti da zero su Linux x86_64 (gcc 11.4, ASan + UBSan). L'agent Windows (Rust) è stato letto ma **non compilato** in questa revisione.

### 9.1 Verificato `[verificato su Linux con ASan/UBSan]`

- Tutti i sorgenti `firmware/src/*.c` compilano con `-Wall -Wextra -Werror` senza avvisi.
- Test firmware: `test_board_setup`, `test_drm_clip`, `test_gaming_summary` 3/3, `test_notify` 2/2, `test_pc_select` 4/4, `test_net_multi_pc` 11/11 (erano 7, +4 nuovi). Nessun errore dei sanitizer.
- Versione `1.3.0` coerente in `settings.h`, `Cargo.toml`, `desk_panel.iss` e nel binario ARM.
- Zip pubblico `DeskPanel-MP157-Buildroot-v1.3.0.zip`: niente `wpa_supplicant.conf`, niente flag SSH, `root` senza password utilizzabile (`*`), `DROPBEAR_ARGS=""`. **Da ricontrollare dopo la ricostruzione** (vedi 9.5).
- Nessuna stringa italiana fissa nell'agent fuori da `i18n.rs`.

### 9.2 Problemi trovati e corretti

| # | Gravità | Problema | Correzione |
|---|---|---|---|
| 1 | **Critico** | Qualsiasi client TCP sulla porta 7777, anche senza codice, riceveva ogni 5 s `board_state`/`board_diag` con il **codice di sicurezza in chiaro**, oltre a comandi e risposte di setup. Con quel codice poteva poi fare OTA e attivare SSH. | `net_rx.c`: ogni connessione ha lo stato `authed` (cavo USB, board senza codice, oppure codice giusto in metriche/`set_board_cfg`). Finché non è autorizzata non riceve nulla (`send_cmd_locked` la salta), non conta nei "2 PC" né nell'arbitrato, e viene chiusa dopo 8 s. |
| 2 | Importante | Socket di rete, pipe di `board_setup` e file OTA venivano **ereditati** dai processi lanciati dalla board (`S41wifi` → `wpa_supplicant`/`udhcpc`, `S50dropbear`): un demone poteva tenere occupata la porta 7777 dopo un riavvio del pannello. | `SOCK_CLOEXEC` su `socket()`, `accept4(..., SOCK_CLOEXEC)`, `pipe2(..., O_CLOEXEC)`, `fopen(..., "wbe")`. |
| 3 | Medio | Installer: la voce `[Run]` per il riavvio silenzioso dopo l'aggiornamento (`--autostart`) avviava l'agent **come amministratore** quando Setup si eleva da solo, cioè solo con l'installazione "per tutti gli utenti" (`/ALLUSERS` o scelta nella finestra). L'installazione normale è per utente (`PrivilegesRequired=lowest`) e non è coinvolta. | `desk_panel.iss`: aggiunto `runasoriginaluser` (comportamento verificato nel sorgente di Inno Setup). |
| 4 | Medio | Connessioni non autenticate occupavano uno slot e venivano contate come "PC collegato". | Risolto insieme al punto 1 (contano solo gli slot autorizzati; timeout 8 s). |
| 5 | Medio | Dopo un **cambio del codice** le connessioni già aperte restavano autorizzate. | `dp_net_rx_set_token`: se il codice cambia, le connessioni via rete devono ripresentarlo (quelle via USB restano valide). |

Nuovi test in `test_net_multi_pc.c` (8–11): client senza codice non riceve nulla e non conta; chiusura dopo 8 s; metriche con codice sbagliato ignorate, con codice giusto autorizzate; cambio codice richiede il nuovo. Gli stessi test **falliscono sul codice precedente** (8 errori) e passano su quello corretto.

### 9.3 Valutato e lasciato com'è (rischi residui)

- **Primo codice impostabile via rete (fiducia al primo uso).** Una board *senza* codice accetta il primo codice da chiunque sulla LAN. Bloccarlo e lasciarlo solo via USB romperebbe il flusso "Genera codice" della pagina *Sistema* con board raggiunta via Wi-Fi: l'agent avrebbe il codice, la board no, e i comandi della board (tasti media, scorciatoie) verrebbero scartati in silenzio. La soluzione giusta è una **conferma sullo schermo della board** ("Accettare il codice da PC-X?"): proposta per il prossimo lotto. Nel frattempo, il percorso consigliato resta la procedura guidata via USB (G), che imposta il codice dal cavo.
- **Codice in chiaro sulla LAN.** Chi intercetta il traffico (stessa rete) lo legge. Proposta futura: challenge-response HMAC invece del codice in chiaro.
- **Due slot occupabili per 8 s** da connessioni ripetute senza codice (disturbo, non accesso). Accettabile su rete di casa.
- **Console seriale**: sull'immagine pubblica `root` non ha password finché non la imposti dalla procedura guidata/SSH, quindi il login da seriale non è possibile. È voluto; va scritto nel README.
- **Spegnere SSH non ripristina `root` senza password**: la password resta impostata (innocuo, Dropbear è spento). Nota per il README.
- `notifications.rs`: il percorso di `wpndatabase.db` nell'URI SQLite non è codificato (`%`, `#`, `?` nel nome utente lo romperebbero). Raro; da sistemare quando si tocca il file.
- Misure CPU del Lotto H su hardware ancora da fare (8.3 punto 3).

### 9.4 Prove aggiuntive su hardware per le correzioni `[da verificare]`

Da aggiungere alla checklist 8.3:

1. **Agent con codice via Wi-Fi**: con codice impostato, collegare l'agent via Wi-Fi → la Home mostra il PC entro 1–2 s, tasti media e scorciatoie funzionano.
2. **Client estraneo**: da un altro PC della LAN `ncat <IP_BOARD> 7777` (o `Test-NetConnection` + telnet) senza inviare nulla → non arriva **nessun** dato e la connessione si chiude dopo ~8 s; la Home non mostra "2 PC".
3. **Cambio codice** dalla pagina *Sistema* con due PC collegati: entrambi tornano visibili entro qualche secondo (quello che non ha il nuovo codice si ricollega da solo dopo averlo ricevuto, oppure va aggiornato a mano).
4. **Board senza codice** (immagine pubblica appena flashata): l'agent via USB funziona normalmente; "Genera codice" in *Sistema* viene accettato.
5. **Riavvio Wi-Fi/SSH** dalla board (cambio rete, attiva/disattiva SSH), poi via SSH si cerca quali processi tengono aperto il socket in ascolto sulla 7777 (`/proc/net/tcp` + `/proc/*/fd`, la BusyBox non ha `netstat -p`) → deve risultare solo `desk_panel`.
6. **Installer**: nessuna prova dedicata. Con l'installazione per utente (quella normale) l'agent non parte mai come amministratore; la correzione riguarda solo l'installazione "per tutti gli utenti", che creerebbe una seconda installazione e non va provata sul PC di tutti i giorni.

### 9.5 Passi per la release `v1.3.0` (li esegui tu)

1. Ricostruire con le correzioni: `.\scripts\build-all.ps1 -BuildArm`, poi `.\scripts\build-buildroot.ps1` **senza** `-WifiSsid`/`-WifiPsk`/`-SshPassword`.
2. Mandarmi l'output finale per ricontrollare lo zip pubblico (nessun dato privato) prima di pubblicarlo.
3. Prove su hardware: 8.3 + 9.4 (almeno 1, 2, 4 di 9.4 prima del tag).
4. Commit di tutte le modifiche, push, tag `v1.3.0`, attendere la CI verde.
5. `gh release upload v1.3.0 buildroot\dist\DeskPanel-MP157-Buildroot-v1.3.0.zip`

### 9.6 Decisione sulla temperatura CPU (7 dicembre 2026)

- Sul PC di sviluppo (Ryzen 5 3600, PawnIO 2.2.0 già presente) il programma di supporto PawnIO risponde `null` anche da amministratore; l'attività pianificata gira ma non legge nulla.
- MSI Afterburner, già in uso, pubblica nella memoria condivisa `MAHMSharedMemory` sia `CPU temperature` (39,9 °C) sia `CPU power` (25,4 W), senza driver nostri né UAC.
- **Deciso con l'utente:** nella `v1.3.1` si **rimuove PawnIO** (programma di supporto, attività pianificata, interruttore) e la temperatura e il consumo CPU arrivano da Afterburner; nuovo campo facoltativo `cpu.power_w` mostrato nella card CPU della Home. Pulizia dell'attività `DeskPanel CPU Temp` e della cartella `C:\Program Files\DeskPanelMP157\cpu-temp-helper` all'aggiornamento.

### 9.7 Prove su hardware della `v1.3.0` (7 dicembre 2026)

`[verificato su STM32MP157F-DK2 e PC Windows]`

- **Flash e procedura guidata:** immagine pubblica `v1.3.0` scritta via USB DFU; procedura guidata completata via CN7 (Wi-Fi "Powerline 1", IP `192.168.1.135`, codice attivo, SSH spento); con SSH spento `ssh` risponde *Connection refused*.
- **Connessione estranea (correzione 9.2 n. 1):** client TCP senza codice sulla porta 7777 → **0 byte ricevuti, connessione chiusa dalla board dopo 8 s**.
- **Ereditarietà dei socket (correzione 9.2 n. 2):** con Dropbear avviato dal pannello, il socket in ascolto sulla 7777 è aperto **solo** da `desk_panel` (controllo via `/proc/net/tcp` + `/proc/*/fd`).
- **Misure CPU (Lotto H)** con `scripts/measure-board.ps1` (30 s per schermata, agent collegato a 0,5 s, prima finestra di 5 s esclusa perché contiene l'avvio):

| Schermata | CPU (di un core) | utente / kernel | VmRSS | SoC | Pixel medi/frame | Render medio |
|---|---|---|---|---|---|---|
| Home | **5,1%** | 3,8% / 1,3% | 5,6 MB | 40,8 °C | ~17.000 | ~9,5 ms |
| Musica | **5,5%** | 5,1% / 0,4% | 5,6 MB | 40,9 °C | ~27.600 | ~14 ms |
| Meteo | **0,8%** | 0,6% / 0,2% | 5,6 MB | 40,5 °C | 0 (nessun cambiamento) | — |
| Gaming | **2,2%** | 1,7% / 0,6% | 5,6 MB | 40,8 °C | ~35.000 | ~5,4 ms |
| Ambient | **3,3%** | 2,9% / 0,4% | 5,6 MB | 40,8 °C | ~9.500 | ~3,9 ms |
| Home senza `DIRTYFB` | 4,9% | 4,1% / 0,9% | 5,6 MB | 40,7 °C | ~18.000 | ~9,5 ms |

  Obiettivi del Lotto H **raggiunti** con ampio margine: Home 5,1% (obiettivo ≤ 15%; prima 18–27%), nessuna schermata sopra il 5,5% (obiettivo ≤ 25%), RAM 5,6 MB (obiettivo ≤ 50 MB). `DIRTYFB` costa ~0,03 ms per frame e la differenza con/senza è nel rumore di misura: si tiene (è il modo corretto previsto da DRM).
- **Script corretti durante le prove:** `measure-board.ps1` si fermava al primo rifiuto SSH (PowerShell 5.1 + `ErrorActionPreference=Stop`) e mandava alla board uno script che finiva con `fi\r` (PowerShell 5.1 aggiunge `\r\n`): ora lo script viene salvato sulla board senza `\r` ed eseguito con stdin chiuso. Tolto anche l'unico carattere non ASCII (`°`), che PowerShell 5.1 mostrava come `Â°`.
