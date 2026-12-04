#ifndef DP_FW_OTA_H
#define DP_FW_OTA_H

#include <stdbool.h>

/**
 * Elabora eventuali pacchetti OTA (`fw_begin`, `fw_chunk`, `fw_commit`) sulla connessione TCP.
 * Restituisce true se il messaggio era un pacchetto OTA (gia' gestito).
 */
bool dp_fw_ota_handle_line(const char *line, const char *req_token);

/**
 * Riavvio richiesto dall'OTA o da `power_ctl`: 0 = nessuno, 1 = riavvia pannello, 2 = riavvia board.
 */
int dp_fw_ota_take_pending_restart(void);

#endif /* DP_FW_OTA_H */
